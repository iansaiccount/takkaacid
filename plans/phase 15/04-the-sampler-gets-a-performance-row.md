# The sampler gets its performance row

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.

**Status: chosen — Design A, with the shared row anchored to the band's bottom on both faces.** The 303 keeps the band's top row empty for
now, as capacity for a later round. Nothing is built yet.

Open `mockup-a-and-b.html` beside this plan in a browser: both designs, both faces, a toggle for each, the numbers side by side, and a
linkable state (`#A/sampler`, `#B/acid`).

## What is wrong today

The sampler's face took the band the 303 spends on its **performance row** for its LFO row, and in doing so it lost seven controls the 303
has had since phase 3: `OCT -`, `OCT +`, `CLEAR`, `RANDOM`, `SHUFFLE`, `DENSITY`, `SCALE`. The player's words: *"I never asked for these to
be removed."* They were not asked for either — the sampler's face was ruled in Task 7 with the LFO row in that band, and nobody noticed
that the band is the performance row's until the machine was played.

Everything the seven controls touch is a fact about the *device*, not about the acid: `OCT -`/`OCT +` write `SharedState::octave`, which
the computer keyboard and the step editor both read; `CLEAR` empties the selected pattern (`ui::clear`'s two-click rule); `RANDOM` rolls a
pattern from the density and scale dials; `SHUFFLE` writes the device's own swing. The sampler plays the same `Pattern` and takes notes
from the same keyboard, so every one of them already means something on it. What the sampler lacks is a row to draw them in.

The row's drawing code is already device-agnostic: `ui::row_perform::draw` takes a `&PanelLayout` and asks the `perform::Perform`
catalogue for each cell. A second caller is the whole of the wiring.

## The player's calls

1. **The pattern controls, `SHUFFLE`, and the dials it shares a cluster with, on the sampler too** — and the player's own guess at the
   cost: *"this change might need a slight redesign of the button rows of both devices (we will probably need to reduce the height a bit and
   make room for 2 rows so it works for the sampler)."*
2. **"A is good"** — the design that moves the bands and gives the performance band two rows.
3. **"Have the existing row anchored to the bottom on both so we find the shared buttons in the same place on both the 303 and the
   sampler."** So the seven shared controls are one row, on the band's bottom row, at the same rects on both faces — `SHUFFLE` is the same
   place whichever machine is on the panel. This is what the first sketch got wrong: it split the acid's row into its two clusters, which
   put `SHUFFLE` on the acid's second row and `OCT -` on its first, so a shared button moved between faces.
4. **"We are effectively going to have space to add an extra row into the 303 should we choose."** With the shared row on the bottom, the
   band's top row is the 303's, and nothing goes in it this round: it is **reserved capacity**, not a hole to fill with filler.

## Design A, bottom-anchored

| Band | Today | Chosen |
|---|---|---|
| strip, top strip | 16..46, 46..102 | unchanged |
| knob band | 114..330, **216** | 114..290, **176** — the dials stay 130 (width-limited: 0.78 × 176 = 137 > 130) |
| performance band | 342..404, **62** | 302..432, **130** — two rows of 62 with the 6 px gap |
| steps | 416..520, **104** | 444..524, **80** |
| switches | 532..590, **58** | 536..590, **54** |
| transport | 600..644 | unchanged |

- **The band's bottom row (370..432) is the shared performance row**, on both faces, from `layout::perform_cells` unchanged: the same seven
  cells, 83.7 × 62, the left cluster of four and the right cluster of three. The *only* change to `row_perform::draw` is which rect it is
  handed.
- **The band's top row (302..364) is the sampler's LFO row** — the heading and the eight cells, at today's 100 × 62, so the LFO row does not
  shrink at all.
- **The band's top row on the 303 is empty and reserved.** A later round can put the acid's own second row there — the obvious candidate
  being the same two-LFO row the sampler has, which would make the row's two halves mean the same thing on both machines. Nothing goes in
  it now: a placeholder control would be a feature nobody asked for.
- **The step keys lose 24 px** (53.6 × 80 instead of 53.6 × 104) and the **switch keys 4 px**; the **drum grid gains 44 px** (it takes the
  bottom of the knob band and the whole of the performance and step bands).

### What this costs, beyond the rows

- **The mixer's unit height is the knob band's** (`MIXER_UNIT_HEIGHT`), so it becomes 176 and every strip and the band keep their design
  pixels — the mixer face's tests and its screenshot move with the constant.
- **Both faces' rows move down 28 px** and the step row down 28, so `tests/panel_layout.rs`, the performance-row and keyboard live tests, and
  every picture of a face (the 303's, the sampler's, the mixer's) are retaken or re-pinned.
- **Nothing on either face shrinks except the step and switch keys.** The 303's row keeps its 62 px cells and its 48 px dials; the sampler's
  LFO row keeps its 62 px.

### Why not B (recorded, so it is not re-argued)

B put the sampler's LFO row in the air the 303's knob band already had under its dials (the knob band is 216 tall and the dials are 130 with
a 26 px caption, so ~57 px of it is unused), leaving every band and the 303 untouched at the price of a 120 px sampler dial and a 56 px LFO
row. It is cheaper and it also puts the shared row where the 303's is today; the player chose A because it shrinks nothing, accepts the band
move, and wants the 303's spare row as capacity.

## The how

```rust
// layout.rs
const BANDS: [(f32, f32); 6] = [
    (46.0 / 670.0, 102.0 / 670.0),   // top strip
    (114.0 / 670.0, 290.0 / 670.0),  // knob band    216 -> 176
    (302.0 / 670.0, 432.0 / 670.0),  // performance  62 -> 130
    (444.0 / 670.0, 524.0 / 670.0),  // steps        104 -> 80
    (536.0 / 670.0, 590.0 / 670.0),  // switches     58 -> 54
    (600.0 / 670.0, 644.0 / 670.0),  // transport
];

/// The performance band's two rows: the row the shared controls live in, and the row above it, which the sampler's LFOs use and the
/// 303 keeps empty for a later round.
pub struct PerformRows { pub top: Rect, pub shared: Rect }

pub fn perform_rows(area: Rect) -> PerformRows { … }   // 62 / gap 6 / 62, snapped to the band's edges

// `PanelLayout::perform` stays the *shared* row's `Row`, so `perform::cell(area, which)` and `row_perform::draw` are unchanged and the
// same rects land on both faces. The top row is `PanelLayout::perform_top: Rect`.
```

- `ui/row_perform.rs`: unchanged but for the doc comment — it reads `l.perform`, which is now the bottom row.
- `ui/sampler_panel.rs`: draws the seven dials into `l.knobs` (176 tall, so the same 130 px dials), the LFO row into `l.perform_top`
  (a new `lfo_row_cells(l.perform_top)`), and calls `row_perform::draw(state, shared, ui, l, s, p)` for the shared row.
- `ui/mod.rs`: unchanged (the sampler arm still calls `sampler_panel::draw`, and `face::step_row` still draws the step row after it).
- `ui/layout.rs`: `MIXER_UNIT_HEIGHT` 216 → 176, and the mixer takes over 410 px of bands instead of 406 — the four extra pixels show as
  face under its band, which is honest (the band keeps its design height).
- `ui/drum_panel.rs`: nothing — the grid reads the bands it takes over, so it grows by itself.
- Nothing in `acid-core`, `state` or `persist` moves. No new atoms, no save-file change.

## Tests

1. **The two rows** (`tests/panel_layout.rs`): `perform_rows` fills the band exactly (top row, `theme::GAP`, shared row, snapped to the band's
   top and bottom), the shared row is 62 tall, and every `perform::Perform` cell lands inside it.
2. **The shared row is in the same place on both faces** — the test the player's correction asks for: `perform::cell(layout.perform.area,
   Perform::Shuffle)` is equal, rect for rect, on a frame of an acid device and a frame of a sampler device, and so is every other shared
   control. It is one assertion per control, driven through `draw_panel` with each kind selected.
3. **The sampler's LFO row** is in `l.perform_top` and inside it, its nine cells do not overlap, and the heading still opens the patch card;
   the acid's top row draws no control at all (a frame of an acid device paints no LFO caption inside `l.perform_top`).
4. **The sampler's dials** stay 130 px: `dials()` draws into a 176-tall band and the relationship `dial >= 130.0` holds (a relation, not a
   pinned call).
5. **The performance row behaves on a sampler** (`tests/sampler_live.rs`, one test per control through `draw_panel`): `OCT -`/`OCT +` move
   `shared.octave`; `CLEAR` arms and then clears the pattern; `RANDOM` writes a different pattern and honours density and scale; dragging
   `SHUFFLE` writes the device's swing.
6. **The drum face** still has its own grid and its own `SHUFFLE`, and its grid is 44 px taller than before; **the mixer's** unit height
   follows the knob band, so its strips and band are the same design pixels on a face whose knob band is now 176.
7. **The face at 0.65×**: every cell of the knobs, the performance band's two rows, the step row and the switches is inside its band, and no
   two cells overlap — on both faces.
8. **The book**: page 10 (`the performance row`) says the row is the machine's and that a sampler has it; page 26 gains the row and a
   section on what each control does on a sampler; `20-reference.md` gains the sampler's row gestures and the words; `check.sh` pins the new
   sentences; `img/sampler-face.png` is retaken, and so are the 303's and the mixer's pictures, with their `img/README.md` rows updated;
   `EAR_TESTING.md`'s sampler section gains a line for `RANDOM`/`SHUFFLE` on the machine.

## Tasks

1. **The bands and the two rows.** `BANDS`, `PerformRows`, `perform_rows`, `PanelLayout::{perform, perform_top}`, `MIXER_UNIT_HEIGHT`, and
   tests 1 and 6's mixer half. Watch `panel_layout`'s pins fail first, then pass. Gates, commit.
2. **The 303's row moves down.** `row_perform::draw` keeps drawing `l.perform`; the acid's live tests and the 0.65× geometry test move to the
   new rects, and the acid's top row is asserted empty. Gates, commit.
3. **The sampler's two rows.** `sampler_panel` draws its dials, its LFO row into `l.perform_top`, and calls `row_perform::draw`; the four
   per-control live tests. Gates, commit.
4. **The book and the pictures.** Page 10, page 26, the reference, `check.sh`'s pins, `sampler-face.png`, the 303's face, `mixer.png`, the
   ear-testing line. Gates, commit.
5. **The review.** A fresh read-only reviewer over the whole branch diff against `main`, as the phase's earlier round had; findings fixed
   with RED→GREEN tests, recorded in this plan's `## Progress`.

## Non-goals

- **Nothing in the 303's reserved top row this round.** It stays empty: a placeholder would be a feature nobody asked for, and the candidate
  worth having there — the acid's own LFO row — is a later round's design.
- **No change to the drum machine**, beyond its grid growing with the bands it already takes over.
- **No new controls**, no new atoms, no save-file change.
- **No second LFO row on the sampler** — nine cells, as they are today.
- **No re-litigating the heading's place** in the LFO row's first cell (Task 7's ruling).

## Progress

- **Design chosen: A, bottom-anchored, with the 303's top row reserved.** The player's four calls are above. Two mockups are committed beside
  this plan, drawn from the layout's own arithmetic in design pixels (rects are the numbers the code would use; shapes are approximations,
  not screenshots): `mockup-a-and-b.html` is the interactive one — both designs × both faces, the numbers in a table, the cost of each in
  prose, and a linkable state; `mockup-a-acid.png` is the chosen design on the 303, where the reserved row is visible; `mockup-a-sampler.png`
  is the chosen design on the sampler with its LFO row above the shared one. Nothing is built: task 1 starts at the bands.
- The HTML page's four figures were rasterised and read one by one with `rsvg` rather than through a browser: `chromium` is not on this
  machine's shell allowlist, so the page itself was not screenshotted. Its markup, CSS and hash routing are hand-checked.
- **Task 1 — the bands and the two rows. Done.** `BANDS` moved to 46..102 / 114..290 / 302..432 / 444..524 / 536..590 / 600..644;
  `layout::perform_rows(area)` splits the performance band into `top` and `shared` (62 each, one `theme::GAP`, snapped to the band's
  edges); `PanelLayout` gains `perform_top: Rect` and keeps `perform` as the **shared** row, so `perform::cell` and `row_perform::draw`
  are unchanged and the same rects land on every face; `MIXER_UNIT_HEIGHT` follows the knob band (216 → 176). Tests:
  `the_performance_band_is_two_equal_rows_with_the_shared_row_at_the_bottom` (the helper, on a synthetic band: edges, equal heights, one
  gap, a 60 px floor so a captioned control fits) and `the_layout_gives_the_shared_row_the_bottom_of_the_band` (through `layout`, at three
  window sizes). **Two phase-2 tests asserted what this round deliberately changes** and were rewritten, with the trade recorded rather
  than the assertion loosened: `the_strip_sits_above_the_top_strip_and_nothing_else_moves_height` now pins the seven heights *and* that the
  bands and their gaps still end at 644; `the_performance_row_sits_between_the_knobs_and_the_steps` loses "the step keys keep their
  height: the row was paid for by growing the panel, not by squeezing the instrument" — the player chose a design that squeezes them by 24
  px — and keeps the relation (a key is the band's full height) plus a 70 px readability floor. Cost if wrong: that sentence was phase 2's
  promise that a new row never costs the pattern editor; this round spends 24 px of it, and the drum grid gains 44 as a side effect.
- **Tasks 2 and 3 — the two faces. Done.** `sampler_panel::draw` takes its LFO row from `l.perform_top` and calls `row_perform::draw` for
  the shared row; `row_perform` itself did not change, because it reads `l.perform` and that is now the bottom row on every face. Tests:
  `the_octave_keys_transpose_a_samplers_pattern`, `clear_empties_a_samplers_pattern_on_the_second_click`, `randomise_rolls_a_samplers_pattern`,
  `the_shuffle_knob_turns_on_a_sampler`, `every_shared_control_lands_in_the_same_place_on_both_faces` (the player's correction made
  checkable: the same drag point turns the swing on a 303 and on a sampler, and every shared cell is inside the shared row and clear of the
  LFO row), and `a_303s_performance_band_has_an_empty_row_above_its_controls` (a click in the reserved row changes no pattern, no octave and
  is not an edit). **A correction to this plan's own wording:** `OCT -`/`OCT +` do not write `SharedState::octave` — they transpose the
  *pattern* an octave (`perform_live`'s test says so, and the sampler's test now proves the same on its face); the keyboard's octave is `Z`/`X`.
  Cost if wrong: the plan's earlier sentence would have described the wrong control.
- **Task 4 — the book. Prose done, pictures in progress.** Page 10 now says the row is every machine's and that a sampler has it in the
  same place; page 26 gains `## The performance row` (what each of the seven does on a sampler, and why the band has two rows); the reference
  describes the two-row band; `check.sh` pins seven new phrases; `EAR_TESTING.md` gains item 10 (a finger on `SHUFFLE` must not move between
  faces). **The pictures are the open item**: the band move and the 24 px step-key squeeze change the 303's face, the sampler's face, the
  mixer (its unit height follows the knob band), the drum grid (+44 px) and every crop taken at a fixed pixel offset. `sampler-face.png`,
  `sampler-lfo.png` and `sampler-card.png` were retaken; the remaining pictures of a face — `first-sound.png`, `running.png`, `knob-row.png`,
  `step-row.png`, `switches.png`, `transport.png`, `35-grid.png`, `mixer.png`, `delay-column.png`, `effect-picker.png`,
  `sidechain-card.png`, `drum-face.png`, `drum-playing.png`, `kit-browser.png`, and the cards photographed over a face (`picker.png`,
  `device-card.png`, `theme-list.png`, `two-devices.png`, `strip.png`, `banks-card.png`, `settings-card.png`, `help-card.png`,
  `clipboard-notice.png`) — are **pending**, each with its state and crop recorded in `img/README.md`. The branch is not ready for its review
  until they are retaken: a picture whose bands moved is a contradiction the eye believes (`AGENTS.md`, *Documentation*).
- **The pictures retaken so far, on `/tmp/takka-guide-15c` and `/tmp/takka-guide-15d`** (`Xvfb :95`, window 1960×1340, a fresh data
  directory each, pointer parked): `sampler-face.png`, `sampler-lfo.png` (a crop of the band's top row, now at design y 302),
  `sampler-card.png`, `first-sound.png`, `running.png`, `knob-row.png`, `step-row.png`, `switches.png`, `transport.png`, `35-grid.png`
  (a `1/32` pattern at the shorter band) and `drum-face.png` (its grid is 44 px taller). Each row in `img/README.md` carries its new state
  and crop.
- **Four pictures needed no retake, and why:** `mixer.png`, `delay-column.png`, `effect-picker.png` and `sidechain-card.png`. The mixer's
  own measurements are absolute design pixels and its scale is `unit = knob band / MIXER_UNIT_HEIGHT`, which was 216/216 and is now
  176/176 — still 1 at the design size — and its region still runs from the knob band's top (114) to 114 + 262 + 8 + 136 = 520. So the
  console's face is pixel-identical; had `MIXER_UNIT_HEIGHT` been left at 216 the mixer would have shrunk by 18 % and every one of those
  pictures would have had to be retaken. `top-strip.png` and `strip.png` are crops of bands this round did not touch (46..102 and 16..46).
- **All the pictures are now retaken.** The second pass, on `/tmp/takka-guide-15e` (a first run: `picker`, `help-card` via `F1`,
  `settings-card` via `F2`, `banks-card`, `device-card`, `theme-list`, `clipboard-notice`, `two-devices` with the theme round trip and
  `strip`) and `/tmp/takka-guide-15f` (a drum device: `kit-browser` and `drum-playing` with its sixteen hats and four kicks), took the
  remaining nine. Two things the pass taught, both now in `img/README.md`: **a key needs the window focused** (`xdotool windowfocus --sync`
  before any `key`, or `F1`/`F2`/`Escape` do nothing and three successive grabs come out identical), and **a card's rows are one lower than
  `device_card::rows` prints with a default card**, because the real card shows its port — `COLOUR` is at 866,658, not 866,624, and `KIT`
  one row under it.
- **The book is whole**: every page says what the panel does, `check.sh` is green, and every picture of a face is a picture of this face.
- **The branch review — one Critical, four Important, and the fixes are in.** A fresh read-only reviewer read the whole diff against `main`
  with this plan's Files/Interfaces blocks and not this session's reasoning. What it found, and what was done:
  - **Critical — the reference said the sampler had no performance row**, two sentences under the one giving it the row: plan 15's old
    truth, left behind, with `check.sh` green because no guard named it. The clause is deleted and a `gone` guard now holds it out; the
    guard was watched failing first.
  - **Important — the drum's dials shrank and nobody owned it.** `dial_area` is 0.55 of the knob band, so shortening the band 216 → 176 took
    the drum's voice dials from 77.8 px to **63.4 (−18 %)** and grew the grid 287.2 → **313.2 (+26, not the +44 this plan claimed)**. Two
    rulings: the *numbers* in this plan and in `img/README.md` are corrected (and "the grid's rows are thinner" was backwards — they are
    taller, 17.95 → 19.57 px a row); and the *design* stays a fraction, because the alternative — a fixed 118.8 px dial row — makes the grid
    291 px and puts a grid cell at 7.6 px on the 0.65× face, under the 8 px floor `the_grid_stays_hittable_at_both_scale_extremes` sets. A
    grid a finger cannot hit is worse than a dial a fifth smaller, so the dials pay, and `the_voice_dials_keep_a_hittable_size_after_the_band_move`
    puts a 60 px floor under them. Cost if wrong: the drum face loses 18 % of its dial size to a change it did not ask for; restoring it
    means taking the height from the grid and lowering that floor deliberately.
  - **Important — plan tests 4 and 7 were never written.** Two relations were missing, and the drum's silent shrink is the proof the class is
    live: `the_knob_band_is_short_enough_that_width_still_sets_a_dial` (`0.78 × height ≥ width` for every knob cell, at two window sizes) and
    the performance band's two rows swept at 0.65× inside `the_sampler_face_fits_the_smallest_window`. Cost if wrong: a later round shortens
    the band again and the dials shrink quietly — the test now fails instead.
  - **Important — `MIXER_UNIT_HEIGHT` was a hand-kept copy of the knob band's height.** It is now derived (`= KNOB_BAND_HEIGHT`), and the
    bands are the one source (`BANDS_PX`, in design pixels, emitting both the fractions and the heights a face scales from;
    `STEP_BAND_HEIGHT` and `SWITCH_BAND_HEIGHT` come from the same table). `the_mixer_scales_with_the_knob_band_it_is_drawn_over` pins the
    relation at the design size, because a stale constant is otherwise invisible to every mixer test.
  - **Important — the reserved row was guarded by a click, not by paint.** `a_303s_reserved_row_paints_nothing` uses a new
    `common::painted_text_rects` (the shared harness, not a second copy) and asserts no *text* lands inside `l.perform_top` on a 303 frame:
    a click at the row's centre could not see a control drawn in its left third, where the sampler puts its heading.
  - **Minors, fixed because the files were open:** the mixer's 406-vs-410 comments; the `perform_cells` summary that had drifted onto
    `PerformRows`; **the step keys' scale constant** — `step_key` divided by the old 104 px cell, so the notes on every keycap had shrunk 23 %
    (12 pt → 9.2) with the band and no test could see it; it divides by `layout::STEP_BAND_HEIGHT` now, and the switch-band test helper
    follows; page 10's lead sentence ("every machine" was false for the drum) and its too-loose pin; `04-the-face.md` gains the band's
    second row and the third face; `SavedLfo::default`'s doc described the default phase 15 replaced; and the renamed
    `the_strip_sits_above_the_top_strip_and_the_bands_still_end_at_644`, whose old name asserted the opposite of what it checks.
  - **Declined by the reviewer, and standing as written:** the pictures (it could not open them — and the one row it could falsify, the
    drum's, was wrong and is fixed); the mockups; the 29 pool recordings; and taste. Its process note is honest too: no shell in its
    session, so it read the branch artefact rather than `git diff` for attribution — the plan-04 hunks are all in files this plan names.
- **The pictures were retaken again after the step-key fix**, because the notes on every keycap went back to their design size: the 303's
  face and its crops, the sampler's face and card, and the cards photographed over the face. The drum's and the mixer's stand, as the step
  keys are not on either.
