# Display font and drum filter height — plan 03

> Follow-up to [`01-ux-tidy-up.md`](01-ux-tidy-up.md) and [`02-spare-key-style.md`](02-spare-key-style.md),
> requested by the player during the layout review. Branch `ux-tidy-up`; no push to `main`.

## What is wrong today

The top strip's pattern and tempo readouts, the sampler/PolySampler `ZONE` selector, the FM/TEXZY `ALGO` selector and
the roll `LEN` selector all paint their value through `display::paint_display`, a hand-drawn seven-segment font with a
dim halo ("drop shadow"). The player prefers the normal proportional face font used everywhere else and asked to lose
the seven-segment look everywhere it appears. The only seven-segment painter is `display.rs`; its call sites are:
`ui/mod.rs` (pattern id and tempo), `ui/sampler_panel.rs` (`ZONE`), `ui/fm_panel.rs` (`ALGO`), `ui/texzy_panel.rs`
(`ALGO`) and `ui/roll.rs` (`LEN`). The guide calls these seven-segment/digital displays in several pages.

The drum face's filter picker is a 42-design-px arrow selector (`boxed::DIAL_BAND_HEIGHT`), while the seven voice dials
beside it are ~58.8 design px tall; other synths' seventh-cell selectors match their tone dials' face height. The player
asked for the drum filter selector's height to match the other knobs.

## Design

### Normal font for every display well

- `ui/display.rs::paint_display` keeps the same recessed well (`p.well` fill and silkscreen outline) and paints the
  value centred in the normal proportional legend font (`theme::legend((rect.height() * 0.45).max(8.0 * scale))`,
  fitted to the well's width with `boxed::fitted_font`), in `p.text`. `text.trim()` is drawn so a tempo's padding
  space does not shift it off-centre. The seven-segment tables, `segments_for`, `paint_segments` and the segment
  constants are removed; `format_pattern`/`format_tempo` keep their output.
- This automatically converts every call site: pattern id and tempo readouts, sampler/PolySampler `ZONE`, FM/TEXZY
  `ALGO`, and roll `LEN`.
- Update stale comments in `stepper.rs`, `roll.rs`, `display.rs` and any other "seven-segment"/"digital display"
  wording in source.

### Drum filter picker matches the voice dials

- Add one shared `drum_panel::dial_diameter(cell)` helper (`cell.width().min(cell.height() * 0.78)`) used by both the
  voice-dial drawing loop and `filter_selector`.
- `filter_selector(l)` is full cell width and its height is `dial_diameter(cell).min(cell.height())`, centred
  vertically in the filter cell — so it matches the voice dials' diameter at every scale instead of the fixed
  42-design-px boxed dial band. Arrows and well still come from `arrow_selector::layout`; ids, learn target, L/B/P
  keys and wrapping stay unchanged.
- Guide page `22-the-drum-machine.md` describes the filter picker as matching the voice dials' height (no longer
  "42 design px").

### Guide and pins

- Update `04-the-face.md`, `20-reference.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`, `28-the-fm-machine.md`,
  `32-the-texzy.md` and `22-the-drum-machine.md` for the normal-font readouts and the drum filter height.
- `docs/guide/check.sh`: replace the `digital \`ZONE\`` pin with normal-font/value-well facts and add gone guards for
  `seven-segment`, `digital display` and `digital \`ZONE\``; add the drum filter height fact and a guard against the
  retired `a 42 design px arrow selector` phrase.

## Tests

- `ui/display.rs`: remove the segment-table tests; add a unit test that `paint_display` paints the trimmed value as a
  proportional text shape centred inside the well and no bar/segment shapes.
- `tests/displays_live.rs`: assert the tempo well and pattern well contain the formatted value as painted **text**
  (`130`/`A1` or the formatted defaults) rather than seven-segment bars.
- `tests/poly_sampler_live.rs`: `LEN` selector test checks the well's painted text changes from `01` to `02` on the up
  arrow instead of counting bars.
- `ui/drum_panel.rs`: `the_two_keys_sit_after_the_seven_dials` expects `filter_selector` height == `dial_diameter(cell)`
  (>= 58 design px at 1×), centred, full cell width, arrows/well contained.
- `tests/drum_live.rs`: existing filter picker tests continue to use derived `filter_selector` rects; add/adjust an
  assertion that the picker matches the dial diameter at the design size.
- Gates: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`; `./docs/guide/check.sh` (guide moved). No screenshots yet (player approval still pending).

## Task list

- [x] **Task 1:** Replace the seven-segment display with the normal proportional font in `ui/display.rs`, update source
  comments, tests and the guide prose/pins/gone guards for the readouts; run all gates + guide check; update Progress;
  commit `feat(ui): paint display wells in the normal face font`.
- [x] **Task 2:** Match the drum filter selector's height to the voice dials in `ui/drum_panel.rs`, update tests and
  guide prose/pins/gone guards; run all gates + guide check; update Progress; commit
  `fix(ui): match drum filter selector height to the voice dials`.

## Non-goals

- No change to any value, format (`A1`, `01`, `130`), arrow/well geometry, learn targets, MIDI behaviour, layout bands,
  box geometry, save format or window size.
- No change to the normal font/legend helper itself or to the spare-key style from plan 02.
- No screenshots or `img/README.md` row updates until the player approves the layout.
- No new labels or controls.

## Progress

- [x] Task 1 — normal font in every display well.
  `ui/display.rs` now paints the trimmed value centred in the normal proportional legend font
  (`theme::legend((rect.height() * 0.45).max(8.0 * scale))`, fitted with `boxed::fitted_font`) in `p.text` over the same
  recessed well; segment constants/tables/`segments_for`/`paint_segments` are gone, and stale seven-segment/digital wording
  was updated in `stepper.rs`, `roll.rs`, `tips.rs` and `display.rs`. Tests: `ui/display.rs` unit test asserts one centred
  proportional text shape for the trimmed value, `p.text` colour and only the well's own rect shapes; `tests/displays_live.rs`
  asserts painted text `130`/`A1` in the two wells; `tests/poly_sampler_live.rs` asserts the `LEN` well text changes `01`→`02`;
  `tests/tape_live.rs` now excludes the text-bearing tempo well while still forbidding text on the deck and tempo arrows.
  Guide prose updated in `04-the-face.md`, `20-reference.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `28-the-fm-machine.md` and `32-the-texzy.md`; `check.sh` pins `normal face font`/`recessed well` and guards
  `seven-segment`, `digital display` and `digital \`ZONE\``. Gates green: `./docs/guide/check.sh` (guide: ok),
  `cargo nextest run --workspace` (3137 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. No screenshots taken (layout approval pending).
- [x] Task 2 — drum filter selector height matches the voice dials.
  `ui/drum_panel.rs` gained `pub fn dial_diameter(cell)` (`cell.width().min(cell.height() * 0.78)`), now called by both
  the voice-dial drawing loop and `filter_selector`; `filter_selector` is full cell width at
  `dial_diameter(cell).min(cell.height())` centred vertically in the filter cell, replacing the fixed
  `boxed::DIAL_BAND_HEIGHT` band (the unused `boxed` import dropped). Unit test
  `the_two_keys_sit_after_the_seven_dials` asserts the picker's height equals `dial_diameter` (>= 58 px at 1x), is
  centred, full cell width and contained with its arrows/well; `tests/drum_live.rs`'s
  `the_voice_dials_keep_their_size_and_the_grid_keeps_its_floor` now uses the helper and asserts the picker matches the
  dial diameter and centres in its cell. Guide page `22-the-drum-machine.md` now says the filter picker is an arrow
  selector as tall as the voice dials; `check.sh` pins that phrase and guards the retired `a 42 design px arrow selector`.
  Gates green: `./docs/guide/check.sh` (guide: ok), `cargo nextest run --workspace` (3137 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. No screenshots taken (layout approval
  pending).
