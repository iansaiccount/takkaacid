# Well font sizes, captions and picker colours — plan 04

> Follow-up to plans [`01`](01-ux-tidy-up.md), [`02`](02-spare-key-style.md) and
> [`03`](03-display-font-and-drum-filter.md), requested by the player during the layout review. Branch `ux-tidy-up`;
> no push to `main`.

## What is wrong today

The recessed value wells print their values at 45 % of the well height (`theme::legend(rect.height() * 0.45)` in
`arrow_selector::paint_well` and `display::paint_display`), which reads small beside a 42–58 px well. The top strip's
`PATTERN` and tempo wells show only `A1` / `130`; the other wells carry a dim right-hand caption (`TR`, `GRID`, `OCT`,
`BARS`, `SCALE`, `FLT`), and the player suggested fitting `PTN` and `BPM` into those two wells too.

Picker value ink is inconsistent: `Transpose` dims `+0` and uses `led_accent` for non-zero; `OCT` uses `led_accent`
whenever a note exists (so `+0` looks active); `GRID` dims `1/16` and accents the other grids; `BARS`, `SCALE`, the
drum filter and the Corgy/Ceazy pickers use `p.silkscreen`/`p.text`, and the display wells use `p.text`. The player
wants one value-colour scheme: the well value uses the accent ink (`led_accent`, the colour of a changed `+1`
transpose), with `TR`/`OCT` dimmed at neutral zero and captions dimmed; `OCT` must follow `Transpose`'s zero-vs-nonzero
rule, and `BARS` (and the other pickers) must use the accent ink.

## Design

### Larger well fonts and `PTN`/`BPM` captions

- Raise the well legend size from `0.45` to **`0.60`** of the well height in both `arrow_selector::paint_well` and
  `display::paint_display` (floor `8.0 * scale` stays). Long value+caption pairs still shrink together via the existing
  `well_font` fit; short values grow to look like their box.
- `display::paint_display` takes a `caption: &str`:
  - non-empty caption: delegate to `arrow_selector::paint_well` as a normal recessed well — value left-aligned, dim
    caption right-aligned, both fitted together;
  - empty caption: keep the centred value in the same well, at the same larger font.
  - `ui/mod.rs` passes `"PTN"` for the pattern readout and `"BPM"` for the tempo readout; the sampler/PolySampler
    `ZONE`, FM/TEXZY `ALGO` and roll `LEN` displays pass `""`.
- One well painter (`arrow_selector::paint_well`) now owns the well face, padding, font sizing and caption ink; `display`
  owns only the formatting and readout wrapper.

### Picker value-ink scheme

- Add one helper in `arrow_selector`:
  `pub fn value_ink(changed: bool, p: &theme::Palette) -> egui::Color32` — `p.led_accent` when changed, `p.silkscreen_dim`
  when neutral/unadjusted.
- Use it everywhere a well prints a value:
  - `DEVICE` `TR`: changed = `semitones != 0`.
  - `PATTERN` `GRID`: `Grid::Sixteenth` neutral (dim), `Grid::ThirtySecond | Grid::EighthTriplet` changed (accent) —
    exhaustive match, no `==`.
  - `PATTERN` `OCT`: changed = `octave.is_some_and(|value| value != 0)`; `+0` or silence is dim, any non-zero octave
    is accent (the `Transpose` rule).
  - `RANDOM` `BARS`, `RANDOM` `SCALE`, drum `FILTER`: changed/active = always accent (`value_ink(true, p)`).
  - Corgy/Ceazy picker wells: accent instead of `p.text`.
  - Display wells (`PTN`, `BPM`, `ZONE`, `ALGO`, `LEN`): accent value, dim captions.
- Captions stay `p.silkscreen_dim`; selector captions outside wells (stepper/ZONE/ALGO below the block) are unchanged.

### Guide and pins

- `04-the-face.md`: the two readouts carry the dim `PTN`/`BPM` captions in their normal-font wells; add the picker value
  ink rule (accent value, neutral `TR`/`OCT` zero and `1/16` grid dimmed, dim captions).
- `10-performance-row.md` (`OCT` section): `+0`/silence is dim, a moved octave is accent.
- `docs/guide/check.sh`: pin the `PTN`/`BPM` captions and the dim-at-zero octave/value-ink facts; keep gone guards
  for the retired display/filter wording.

## Tests

- `ui/display.rs`: font size is 60 % of the well height; captioned display paints value + dim caption (`PTN`/`BPM`
  style, value left / caption right), empty caption stays centred; value ink is `led_accent`.
- `ui/arrow_selector.rs`: `value_ink(true)`/`value_ink(false)` are `led_accent`/`silkscreen_dim`.
- `tests/displays_live.rs`: tempo well holds the tempo value and `BPM`, pattern well holds `A1` and `PTN`, both value
  text in `led_accent` and captions in `silkscreen_dim`.
- `tests/pattern_box_live.rs`: `OCT` `+0`/silence dim and `+1` accent; `GRID` `1/16` dim and `1/32` accent (existing
  test kept); `GRID` caption and value text present.
- `tests/random_box_live.rs`: `BARS` and `SCALE` values use `led_accent`; captions dim.
- `tests/drum_live.rs`: filter well value uses `led_accent`, `FLT` caption `silkscreen_dim`.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh`. No screenshots yet (player approval still pending).

## Task list

- [x] **Task 1:** Raise well font sizing to 60 % in `arrow_selector::paint_well` and `display::paint_display`, add the
  `caption` parameter with `PTN`/`BPM` on the top readouts, update tests and the guide caption pin; run gates + guide
  check; update Progress; commit `feat(ui): larger well legends and PTN/BPM readout captions`.
- [x] **Task 2:** Add `arrow_selector::value_ink` and apply the accent/dim value-ink scheme to every picker and display
  well (`TR`, `GRID`, `OCT`, `BARS`, `SCALE`, drum filter, Corgy/Ceazy pickers, readout/stepper display wells), update
  tests and guide pins; run gates + guide check; update Progress; commit
  `fix(ui): unify picker value ink and dim the neutral octave`.

## Non-goals

- No change to any displayed value/format, arrow geometry, well geometry, learn targets, MIDI, layout bands, save
  format or window size.
- No change to the normal font helper, spare-key style (plan 02), display formatting or drum filter height (plan 03).
- No screenshots or `img/README.md` row updates until the player approves the layout.

## Progress

- [x] Task 1 — larger well legends and PTN/BPM captions.
  `arrow_selector::paint_well` and `display::paint_display` now size their base legend at 60 % of the well height (floor
  `8.0 * scale` unchanged). `display::paint_display` takes `caption: &str`: non-empty trims the value and delegates to
  `arrow_selector::paint_well` (value left in `p.text`, dim caption right, fitted together); empty keeps the centred value
  in the same well at the larger font. `ui/mod.rs` passes `"PTN"` for the pattern readout and `"BPM"` for tempo;
  sampler/PolySampler `ZONE`, FM/TEXZY `ALGO` and roll `LEN` pass `""`. Value colours are unchanged (plan Task 2 owns
  the accent/dim scheme). Stale comments in `display.rs` and `arrow_selector.rs` updated. Tests: `ui/display.rs` asserts
  60 % size for the centred empty-caption well and value-left/dim-caption-right in a shared 60 % font for a captioned
  well; `tests/displays_live.rs` asserts the tempo well holds `130` and `BPM` (dim silk) and the pattern well holds `A1`
  and `PTN` (dim silk). Guide: `04-the-face.md` readouts carry the dim `PTN`/`BPM` captions, value left and caption
  right; `check.sh` pins the `dim PTN caption` and `dim BPM caption` phrases, `the value at the left` and
  `its caption at the right`. Gates green from `rust/`: `cargo nextest run --workspace` (3138 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; from repo root
  `./docs/guide/check.sh` (guide: ok). No screenshots taken, `img/README.md` untouched, no `takka-acid` or `Xvfb`
  launched.
- [x] Task 2 — unified picker value ink and neutral octave dimming.
  Added `arrow_selector::value_ink(changed, p)`: `led_accent` when changed/active, `silkscreen_dim` at neutral. Applied it
  to `DEVICE` `TR` (changed = `semitones != 0`), `PATTERN` `GRID` (exhaustive match: `1/16` dim, the other grids accent),
  `PATTERN` `OCT` (changed = `octave.is_some_and(|value| value != 0)`, so `+0`/silence is dim and a moved octave is
  accent), `RANDOM` `BARS` and `SCALE`, the drum `FLT` filter well, both Corgy and both Ceazy picker wells (always accent),
  and `display::paint_display` values in both the captioned and centred paths (captions stay `silkscreen_dim`).
  Tests: `ui/arrow_selector.rs` pins `value_ink(true)`/`value_ink(false)`; `ui/display.rs` now expects `led_accent` for
  both value paths; `tests/common/mod.rs` gained `painted_text_inks` (rect + text + colour) so well assertions check ink
  in place; `tests/displays_live.rs` asserts `PTN`/`BPM` values accent and captions dim; `tests/pattern_box_live.rs`
  asserts `GRID` `1/16` dim, `GRID` caption dim, `1/32` accent, and `OCT` `+0`/silence dim with `+1` accent;
  `tests/random_box_live.rs` asserts `SCALE` and `BARS` values accent and captions dim; `tests/drum_live.rs` asserts the
  filter label accent and `FLT` caption dim. Guide: `04-the-face.md` adds the readout/value-ink rule and the neutral
  dims; `10-performance-row.md` updates the `OCT` and `GRID` ink rules; `23-pattern-grids.md` replaces its old
  dim-at-`1/16`-and-lit sentence with the same accent/dim rule (the new gone guard caught it); `check.sh` pins the
  value-ink facts and guards the retired `dim at 1/16 and lit` wording. Gates green from `rust/`:
  `cargo nextest run --workspace` (3140 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; from repo root `./docs/guide/check.sh` (guide: ok). No screenshots, `img/README.md` untouched, no
  `takka-acid` or `Xvfb` launched.
