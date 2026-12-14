# MASH — a random trim roll in the edit card

## What is asked

A single `MASH` key in the patch edit card to roll a random playback `start`, `end` and sustain loop for the selected
zone, for random creativity, while making sure the sample still sounds — not just the tail.

## Design

- `TrimKey` gains `Mash` (`MASH`), before `CLOSE`; `Control::TrimMash` gets its own ASCII tip. The trim row now has seven
  keys and the fit test keeps proving they do not overlap at 0.65×.
- `sampler_panel::mashed_region(len, seed) -> Region` is pure and seeded (reusing `randomise::Rng`, made `pub(crate)`):
  - playback `start` lands in the first half of the file; `end` is at least a quarter of the file later, so the region
    always contains a substantial span that begins in the body rather than just the tail;
  - a loop is rolled on or off: a looped region has `loop.start` in the first half and `loop.end` at least an eighth of
    the file later; both stay inside the file;
  - the result goes through `Region::clamped(len)`, so the existing independent-loop invariants hold.
- The card's `MASH` arm seeds from the wall clock (the randomise precedent), sets `edit.preview`, updates `last_loop` to the
  rolled sustain, and returns one `EditAnswer::Trim` when the region changed. The draft model applies it like any other trim.
- Book page 26/20 mention `MASH` and its guarantee; `EAR_TESTING.md` gains check 23; `check.sh` pins `MASH`;
  `sampler-edit.png` is retaken because the key row gained a key and `img/README.md`'s row updated.

## Tests

- `tests/sampler_live.rs`: `mash_rolls_a_sound_region_within_the_sample` over many seeds (file bounds, min span, body
  start, min loop span, deterministic, both looped and one-shot outcomes) and `mash_button_rolls_a_trim_in_the_edit_card`
  (painted `MASH`, click asks one `TrimZone` with a valid rolled region).
- Fit test already walks `TrimKey::ALL`, `key_rects`, and painted labels — it covers the seventh key.
- Gates: workspace test/clippy/fmt and `./docs/guide/check.sh`.

## Non-goals

- No audio-path change, no new save field, no change to manual drag/time/LOOP rules.

## Progress

**Implemented.** `randomise::Rng` is `pub(crate)`; `TrimKey::Mash` (`MASH`, before `CLOSE`, `ALL` length 7) maps to `Control::TrimMash`;
`sampler_panel::mashed_region(len, seed)` rolls the playback region and optional loop under the stated bounds and clamps
through `Region::clamped`; the card arms `MASH` from the wall clock, remembers `last_loop` and sends one `EditAnswer::Trim`.
Book 26/20, `EAR_TESTING.md` check 23, `check.sh` pin and `sampler-edit.png` (fresh `Xvfb :107`, `/tmp/takka-guide-20d`) updated.
**Tests:** `mash_rolls_a_sound_region_within_the_sample` and `mash_button_rolls_a_trim_in_the_edit_card` are green; the edit-card
fit test covers the seventh key. Gates all green: workspace test, clippy `-D warnings`, `fmt --check`, guide check, and
`cargo check -p acid-app --all-targets`.
**Review:** fresh read-only reviewer found no P0/P1 and four P2 notes; all acted on. (1) `start`/`loop_start` could land on
`len / 2`, now `half.saturating_sub(1)` makes "first half" strict and the test asserts `< half`. (2) The tip and guide pages 20/26
now say MASH turns the sustain loop on or off. (3) Added `mash_tiny_and_empty_samples_stay_valid` over lengths 0, 1, 2, 3, 7
and the card test now also pins `edit.preview` and `edit.last_loop`. (4) This Progress line updated. The `.unwrap_or(0)` wall-clock
fallback nit is left standing: `Rng::new` remaps zero and the outcome is identical, so no behaviour changes.
