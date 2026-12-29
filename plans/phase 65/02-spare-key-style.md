# Spare-key style pass — plan 02

> Follow-up to [`01-ux-tidy-up.md`](01-ux-tidy-up.md), requested by the player after seeing the new `COPY`/`PASTE`
> keys. Branch `ux-tidy-up`; no push to `main`.

## What is wrong today

The new `COPY` and `PASTE` spare keys in the `PATTERN` box use the panel's key style (`transport`'s key face: rounded
slab with a silkscreen outline, lit slab as `panel_raised`, proportional legend). The bottom-left spare keys in every
other box (LFO `SHAPE`/`DEST`, effect `SYNC`/`PING`/`FAST`/`SC`/`1/2`/`SOURCE`/`MOD`, `RANDOM` `POLY`/`MONO`/
`SWAP`/`RESET`, CHOPPER `RESET`, Junior/Ceazy/Corgy keys) are still painted by `boxed::paint_key`: flat fill, no
outline, monospace 9 px legend, and a bright `led_on` fill when lit. The player asked for the COPY/PASTE style
throughout, and for these buttons to be a little bigger because the small font is hard to read.

## Design

- `boxed::paint_key` / `paint_key_revealed` adopt the COPY/PASTE key painter exactly:
  - `theme::key_face` (rounded slab, silkscreen stroke, unlit `key_face`, lit `panel_raised`) with
    `transport::key_scale(rect)` for corner radius and stroke width.
  - `theme::legend(10.0 * scale)` proportional legend, fitted to the key width as the transport keys fit theirs
    (`key_caption_font` behaviour); unlit ink `palette.silkscreen`, lit ink `palette.lit_ink`; mnemonic underline
    ink stays `led_accent` unlit and `lit_ink` lit.
  - `boxed::paint_key_disabled(painter, rect, caption, scale, palette)` paints the same face and fitted legend in
    `palette.silkscreen_dim`; used for the unavailable `PASTE` key.
- `SPARE_HEIGHT` grows from `14.0` to `18.0` design px; the spare keys keep their current bottom inset
  (`PAD + 1.0`, 4 design px, still inside the box inner edge and clear of the heading text) so the extra height grows
  upward (top `38` → `34` design px). Width stays `26.6` design px so the heading column, the 77.1-wide
  `CLEAR`/`REVERSE` keys and all other geometry pinned by plan 01 do not move.
- `COPY` and `PASTE` draw through the same boxed painter (with revealed Ctrl mnemonic underlines, hover ring/cursor,
  tip, holding collar, notice and paste request unchanged), so their caption size matches the rest. Factor the
  held-modifier label/mnemonic calculation in `ui::controls` so `switch_key_tip` and the two spare keys share it.
- Everything else about the keys is unchanged: ids, tips, learn targets, click behaviour, disabled states, key
  geometry, no glyphs, ASCII labels.

## Tests

- `ui/boxed.rs`: new key composition uses the outlined key face (unlit `key_face`, lit `panel_raised`) and the
  proportional 10 px legend fitted to width; disabled variant draws `silkscreen_dim` on the unlit face; spare height
  is 18 design px and bottom inset stays 4.
- `ui/section_box.rs`, `tests/pattern_box_live.rs`: spare height expectation `14` → `18`; COPY/PASTE still the
  first two spares, copy text/collar/notice, paste disabled/enabled, ids unique.
- `tests/shortcuts_live.rs`: underline checks for COPY/PASTE use the fitted boxed/transport font for the spare rect.
- Live tests that asserted the old lit `led_on` fill on boxed keys (`tests/random_box_live.rs`,
  `tests/face_groups_live.rs`, and any other failing) updated to the new lit slab `panel_raised`; unlit stays
  `key_face`; dark key-face / lit-ink assertions still prove the state. Add a live check that a spare key in another
  box (e.g. RANDOM mode/SWAP or an LFO spare) paints with the outlined key face, not the old flat key.
- Existing gates from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.

## Task list

- [x] **Task 1:** Update `ui/boxed.rs`, `ui/pattern_box.rs`, `ui/controls.rs` and the tests above; run failing tests
  first, implement, run all gates, update this plan's `## Progress`, commit
  `feat(ui): spare keys use the outlined key style and a bigger font`.

## Non-goals

- No change to the bottom action row, arrow pickers, clear/reverse/shuffle geometry, scale picker, drum logic, save
  format, MIDI templates or window size.
- No guide prose rewrite beyond what the screenshot pass will show; screenshots stay on hold until the player
  approves the layout.
- No new hover ring on boxed keys beyond COPY/PASTE's existing ring; no `transport::key_scale` floor change (arrows
  and other keys keep their current scale).

## Progress

- [x] Task 1 — spare-key style and size pass. `boxed::paint_key`/`paint_key_revealed` now paint the outlined key face
  (`theme::key_face` at `transport::key_scale(rect)`) with a proportional `theme::legend(10.0 * scale)` legend fitted by
  the shared `key_caption_font` (made `pub(super)` in `transport` for this); `boxed::paint_key_disabled` paints the same
  face and fitted legend in `silkscreen_dim`. `SPARE_HEIGHT` is 18 design px with the bottom inset pinned to `PAD + 1.0`
  (4 design px), so the spare top rises from 38 to 34 design px at unchanged 26.6 design px width. `COPY`/`PASTE` draw
  through the boxed painter (mnemonic reveal, hover ring/cursor, tip, holding collar, notice and paste request preserved),
  sharing the held-modifier label/mnemonic helper `controls::held_label` with `switch_key_tip`. Tests added/updated in
  `ui/boxed.rs` (face/legend/disabled/mnemonic/spare geometry), `ui/section_box.rs`, `tests/pattern_box_live.rs`,
  `tests/shortcuts_live.rs`, `tests/random_box_live.rs`, `tests/face_groups_live.rs` and `tests/mixer_live.rs`. First
  failing run confirmed before implementation. Ruling: the mixer's spare/heading clearance test bound moved from a
  conservative 32 design px name line to 30 (the 10 px name legend centred on 22 ends near 28.4; the taller spares now
  start 31 design px below the heading top), keeping the test's guarantee that no spare covers the heading name. Gates
  green from `rust/`: `cargo nextest run --workspace` (3138 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Screenshots and guide photos remain on
  hold pending the player's layout approval; no `takka-acid` or `Xvfb` was launched. Player review tweak (2026-12-29):
  shrunk the boxed-key legend from 11 to 10 design px (`KEY_LEGEND_SIZE = 10.0`, tests updated); gates green
  (`cargo nextest run --workspace` 3138 passed, 1 skipped; clippy `-D warnings`; `cargo fmt --check`).
