# The sampler gets its performance row

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.

**Status: proposed — the geometry is the player's to choose (Design A or Design B, below). Nothing is built yet.**
Open `mockup-a-and-b.html` beside this plan in a browser: one self-contained page with both designs and both faces, a toggle for each,
the numbers side by side, and a linkable state (`#A/sampler`, `#B/acid`).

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

## What the player asked for

The pattern controls, `SHUFFLE`, and the density and scale dials it shares a cluster with, on the sampler as well — and the player's own
guess at the cost: *"this change might need a slight redesign of the button rows of both devices (we will probably need to reduce the
height a bit and make room for 2 rows so it works for the sampler)."*

That is **Design A** below. **Design B** reaches the same end without moving a single band, and is what this plan recommends.

## Two designs

### Design A — the bands move, and both faces get two rows

![Design A: the performance band becomes two rows, on both faces](mockup-a-two-rows.png)

| Band | Today | Design A |
|---|---|---|
| knob band | 216 | **176** (its dials stay 130: they are width-limited, and 176 × 0.78 = 137 > 130) |
| performance | 62 | **130** — two rows of 62 with the 6 px gap |
| steps | 104 | **80** (sixteen keys 53.6 × 80 instead of × 104, and the drum grid's sixteen rows thinner) |
| switches | 58 | **54** |
| transport | 44 | 44 |

- **The acid's row splits into its own two clusters**: `OCT -` `OCT +` `CLEAR` `RANDOM` above (the things played while the pattern runs),
  `SHUFFLE` `DENSITY` `SCALE` below (the things that shape the next roll). The split is `perform::Perform::LEFT`/`RIGHT` made visible —
  the catalogue has carried the grouping since phase 3, and `perform_cells` already draws the two clusters against the two walls.
- **The sampler's two rows** are its LFO row (heading + four cells per LFO, unchanged at 62) and the whole performance row.

**Cost.** Every band constant and the tests that pin them move; the mixer's unit height is the knob band's (216) and derives its strips
from it, so the mixer face's geometry, tests and screenshot move with it; the drum grid gains 44 px of height and the step keys lose 24;
both faces get new screenshots and the 303 gains a face change the player will see. In exchange, nothing on either face shrinks: every
cell keeps its 62 px height and its dial its 48–48.4 px.

### Design B — the sampler's row is its own; no band moves (recommended)

![Design B: the sampler's knob band splits into dials and an LFO row](mockup-b-sampler-face.png)

The sampler's **knob band** (216) splits into its seven dials and its LFO row; the performance band is then free for the acid's row, which
the sampler draws exactly as the 303 does.

| Region | Today | Design B |
|---|---|---|
| knob band | 216, one row of seven dials | **154 for the dials + 6 gap + 56 for the LFO row** |
| sampler dials | 130 | **120** (the dial row's height caps it: 154 × 0.78 = 120.1) |
| LFO row | 62 (in the performance band) | **56** — its dials 48.4 → 43.7, its key text 18.3 → 16.5 |
| performance band | 62, the acid's | **unchanged**, and the sampler now draws the acid's row in it |
| steps, switches, transport | — | **unchanged** |
| the 303's face | — | **unchanged in every pixel** |

**Cost.** The sampler's seven dials are 7.7 % smaller than the acid's, and its LFO row is 6 px shorter than it is today. Nothing else
moves: no band constant, no mixer geometry, no drum grid, no step key, no 303 screenshot. Both faces read as one instrument with a
slightly different row count, which is honest — the sampler has a row the 303 does not.

**Why recommend it.** It buys every control the player asked for with one layout helper and one more caller of `row_perform::draw`,
and the risk sits entirely inside the sampler's own face. Design A's price is paid by every face and by the mixer, for 6 px of LFO row.

## The how (Design B)

```rust
// layout.rs — beside `perform_cells` and `mixer_areas`, because it is geometry and not a view.
/// The LFO row's design height, taken from the knob band: the dials above it are width-limited at 130 down to 167 px, so the row can
/// have 56 and cost the dials 10 px of diameter rather than 30.
pub const LFO_ROW_HEIGHT: f32 = 56.0;

/// The two rows the sampler's knob band holds: its seven dials, and the LFO row under them.
pub struct SamplerRows { pub dials: Row, pub lfo: Rect }

pub fn sampler_rows(knobs: Rect) -> SamplerRows { … }   // dials = knob_cells(area, KNOB_COUNT), lfo = the strip under it
```

- `ui/sampler_panel.rs`: `draw` takes its dial cells from `sampler_rows(...).dials`, and the heading and LFO cells from `.lfo`
  (`heading_cell`, `lfo_cell` and `zone_cell` all read the new rects). It then calls `row_perform::draw(state, shared, ui, l, s, p)` — the
  acid's own row, in the acid's own band, from the acid's own function.
- `ui/mod.rs`: unchanged (the sampler arm still calls `sampler_panel::draw`, and `face::step_row` still draws the step row after it).
- Nothing in `acid-core`, `state`, `persist`, the mixer or the drum face moves.

## Tests

1. **The split** (`layout.rs`'s tests, or `tests/panel_layout.rs`): the dial row and the LFO row are inside the knob band, the gap between
   them is `theme::GAP`, they touch its top and bottom exactly, they do not overlap, and the dial row is tall enough for a dial of at least
   `120.0` — a *relation* (`height * 0.78 >= 120.0`), not a pinned pixel count, so tuning `LFO_ROW_HEIGHT` cannot silently shrink the dials
   past usability.
2. **The sampler's face** (`tests/sampler_live.rs`): the seven dials, `ZONE`, the heading and the eight LFO cells are each inside their own
   rect and none overlaps another; the heading still opens the patch card; the face fits 0.65× with every cell in-band.
3. **The performance row on a sampler** (`tests/sampler_live.rs`, one test per control, all through `draw_panel`): `OCT -` and `OCT +`
   move `shared.octave`; a click on `CLEAR` arms it and a second clears the pattern (the acid's two-click rule); `RANDOM` writes a
   different pattern and honours density and scale; dragging `SHUFFLE` writes the device's swing. Each asserts the `SharedState`, not a
   helper.
4. **The drum face still has none of it** (`tests/drum_live.rs` or the nearest): its grid and its own `SHUFFLE` are unchanged, and the
   performance row's cells are not drawn there.
5. **The book** (`./docs/guide/check.sh`): page 26 gains the row and a section on what each control does on a sampler; page 10 says the
   row is the machine's and that a sampler has it; `20-reference.md` gains the sampler's row gestures and words; `check.sh` pins the new
   sentences; `img/sampler-face.png` is retaken and its row in `img/README.md` updated; `EAR_TESTING.md`'s sampler section gains a line
   for `RANDOM`/`SHUFFLE` on the machine.

## Tasks

1. **The split.** `layout::LFO_ROW_HEIGHT`, `SamplerRows`, `sampler_rows`, and its relation test. Watch the test fail (the helper does not
   exist), then pass. Gates, commit.
2. **The face draws the split.** `sampler_panel` reads the two rows; `heading_cell`/`lfo_cell`/`zone_cell` follow; the sampler-live tests
   move to the new rects and the overlap/containment assertions are added. Gates, commit.
3. **The performance row.** `sampler_panel::draw` calls `row_perform::draw`; the four live tests per control plus the drum-face negative.
   Gates, commit.
4. **The book.** Page 26, page 10, the reference, `check.sh`'s pins, the retaken picture, the ear-testing line, and a `## Progress` entry
   that says what each design would have cost. Gates, commit.

## Non-goals

- **No change to the 303** under Design B: its performance row, its knob band and its step row stay as they are, and its page and
  screenshots stay valid. (Under Design A they all move — that is the cost the player is choosing between.)
- **No change to the drum machine.** It has its own `SHUFFLE` in its own row and no performance row, which stays true.
- **No new controls**, no new atoms, no save-file change: the seven controls already exist and already carry learn targets and tips.
- **No LFO page or second row of LFOs** — the row is nine cells, as it is today.
- **No re-litigating the heading's place** in the LFO row's first cell (Task 7's ruling).

## Progress

- **Design proposed, awaiting the player's call between A and B.** Three mockups are committed beside this plan, all drawn from the
  layout's own arithmetic in design pixels (the rects are the numbers the code would use; the shapes are approximations, not screenshots):
  `mockup-a-and-b.html` is the interactive one — both designs × both faces in a browser, with the numbers in a table, the cost of each in
  prose, and a linkable state; `mockup-b-sampler-face.png` is the recommended design's whole face; `mockup-a-two-rows.png` is the
  alternative's two bands, on both machines. Nothing is built: the plan's tasks start at the geometry, and every one of them is downstream
  of which design wins.
- The HTML page's four figures were rasterised and read one by one (rsvg) rather than through a browser: `chromium` is not on this
  machine's shell allowlist, so the page itself was not screenshotted. Its markup, CSS and the hash routing are hand-checked; a reader who
  opens it sees four panels, one at a time.
