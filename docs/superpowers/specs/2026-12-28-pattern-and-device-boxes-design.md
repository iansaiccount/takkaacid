# The PATTERN and DEVICE boxes and the transpose selector — design

## Intent and why

Phase 60's performance band is reorganised into three matching bordered sections, so every face reads as the same
instrument: `DEVICE` on the left (under `ADSR`), `PATTERN` in the middle (under `LFO1`) and `RANDOM` on the right
(under `LFO2`). The player asked for this after seeing the first `RANDOM` box and the LFO boxes:

- `OCT -`, the octave readout, `OCT +`, `SHUFFLE` and `REVERSE` move into a bordered `PATTERN` box, the same size as
  `RANDOM` (312 × 112 design px) and directly to its left. `CLEAR` sits bottom-left in the same spare-key slot an
  LFO's `SHAPE` key occupies, with the CHOPPER's `RESET` beside it in the `DEST` slot.
- Everything else in the performance band's middle moves into a bordered `DEVICE` box on the left, titled `DEVICE`:
  the face's patch/sample/break heading button, the face's own keys (`STRETCH`/`QUALITY`, `REPITCH`/`RESTART`) and
  the transpose control.
- The transpose control becomes one BARS-style selector (two stacked arrow keys and a value well) instead of two large
  buttons and a separate readout: the arrows step the displayed device up/down a semitone and the well shows the
  signed semitone value and `TRANS`.
- **Drums are left exactly as they are for now** (old face, old transport row, no new boxes): the player will pick
  them up in a following round. That is explicit technical debt, not an oversight.
- **The transport row is left exactly as it is for now** — including its `REVERSE`, `TRANS -`, transpose readout,
  `TRANS +`, `GRID`, grid well and `LEARN` cells — while the new `PATTERN` box and `DEVICE` transpose selector are
  added separately. So until the transport-row/drums follow-up, non-drum faces carry both the moved control in its new
  box and the old transport-row copy. This is deliberate temporary duplication so the player can settle the drums
  before the transport row changes.
- The three boxes, their cell grids and the BARS-style arrow selector share one implementation (`section_box`,
  `arrow_selector`) so the drums follow-up can reuse the same pieces.

## Goals

- Three bordered 312 × 112 sections across the performance band, aligned with the knob band's three 312-wide boxes
  (`ADSR`, `LFO1`, `LFO2`), with the same border/title style as `RANDOM` and the existing `boxed` language.
- `PATTERN` box on every non-drum face:
  - title `PATTERN` top-left in its heading column;
  - `CLEAR` in spare slot 0 and (CHOPPER only) `RESET` in spare slot 1, bottom-left of the heading column, in the
    same small-key cells as an LFO's `SHAPE`/`DEST` keys;
  - main top row (the LFO dial visual band, 7 design px inset, 42 high): `OCT -`, octave readout well, `OCT +` in
    three equal cells;
  - main bottom row (the band's shared row, 62 high): `SHUFFLE` dial and `REVERSE` key in two equal cells; keys use
    the 42 px band height centred in the row.
- `DEVICE` box on every non-drum face:
  - title `DEVICE` top-left in its heading column;
  - the face's patch/sample/break heading button (card door) bottom-left in the heading column, heading-column width
    × 42 high, vertically centred in the bottom row; absent on `ACID` (which has no heading there);
  - main top row: the face's own keys in equal cells across the main area, 42 high — `STRETCH` + `QUALITY` on
    `SAMPLER`/`POLYSAMPLER`/`CHOPPER`; `REPITCH` + `RESTART` + `STRETCH` + `QUALITY` on `RE-PLAYER`; none on
    `FM`/`JUNO`/`TX81Z`/`ACID`;
  - main bottom row: transpose selector right-aligned to the box's inner right wall, BARS selector width (100 design)
    × 42 high vertically centred; two stacked arrow keys on the left and a value well showing the signed semitone
    count and `TRANS`, painted like `BARS`; up/down arrows dispatch `transport::Request::Transpose(±1)`; each arrow
    keeps its existing learn target (`TransposeUp`/`TransposeDown`, same saved-target bytes) with new stable ids
    `device-transpose-up` / `device-transpose-down`.
- `RANDOM` box unchanged in behaviour and geometry (draws through the shared section and arrow-selector geometry).
- `DRUMS` face and transport row untouched; transport row keeps its old cells on all faces for now.
- Tests for geometry, fit at 700×400 / 0.65× / 1.0× / 1.6×, every face's box contents, interactions, learn targets,
  drum exception and transport-row unchanged behaviour.
- Guide pages, `docs/guide/check.sh` pins/gone guards, help-card budget decision and screenshots (retaken only after
  the player checks the new layout) updated.

## Non-goals

- No change to the transport row (its cells, ids, reading and drawing) or to `DRUMS`.
- No change to LFO boxes, `RANDOM` controls' behaviour (`NOW`/`DENSITY`/`SCALE`/`AMOUNT`/`REPEAT RANDOM`/`BARS`),
  `SHUFFLE`/octave/clear/reverse/transpose/STRETCH/QUALITY/REPITCH/RESTART behaviour, patch/sample/break cards,
  mixer, switch rows, transport logic (`transport::Request::Transpose` and `apply_transpose`), or save format.
- No new MIDI learn targets or shipped-template changes: the moved controls keep their existing targets/bytes.
- No audio-engine or state changes.

## Layout

Design pixels, panel 980 × 670; performance band y `322..434` (112 = 44 upper + 6 gap + 62 shared), content x `16..964`
(948 wide).

- **Columns:** three boxes derived exactly as the knob band's ADSR/LFO columns: width `boxed::column_width(band.width())`
  (312 at design), gap `theme::GAP`; `DEVICE` = column 0 (`16..328`, under `ADSR`), `PATTERN` = column 1
  (`334..646`, under `LFO1`), `RANDOM` = column 2 (`652..964`, under `LFO2`). Add `layout::box_columns(area) -> [Rect; 3]`
  and use it for both `knob_rows` and the performance boxes.
- **Section geometry (`ui::section_box::Section`):** `outer` = column rect; `inner = outer.shrink(3 × unit)`; `heading` =
  left heading column inside `inner`, full inner height; `spares` = three equal small keys at the bottom-left of the
  heading column with the LFO box's spare-key geometry (width `(heading.width() - 2*GAP)/3`, height 14, bottom inset 4
  from `outer.bottom()`); `main_top` = x from `heading.right() + GAP` to `inner.right()`, y = the LFO dial visual band of a
  56-high box at the top (`boxed::dial_band`: 7 design px inset, 42 high); `main_bottom` = x as `main_top`, y from the
  shared row top (50 from box top) to `outer.bottom()` (62 high).
  - Heading width: `PATTERN` and `DEVICE` use `boxed::heading_width` (the LFO heading fraction, 30 % of inner width);
    `RANDOM` keeps its derived width (`inner.width - REPEAT_RANDOM_WIDTH - BARS_WIDTH - 2*GAP`).
  - `cells(area, count)` splits an area into `count` equal cells with `theme::GAP`.
- **PATTERN:** heading title `PATTERN`; `CLEAR` = `spares[0]`; CHOPPER `RESET` = `spares[1]`; top cells
  `OCT -`/readout/`OCT +` = `cells(main_top, 3)`; bottom cells `SHUFFLE` dial cell = `cells(main_bottom, 2)[0]`,
  `REVERSE` key = `cells(main_bottom, 2)[1]` with key height `main_top.height()` (42) centred in its cell.
- **DEVICE:** heading title `DEVICE`; patch/sample/break heading button = heading-column width × 42, centred vertically
  in `main_bottom`, left edge at `inner.left()` (or a small inset); top keys = `cells(main_top, count)` with count 2
  (sampler/poly/chopper), 4 (re-player) or 0; transpose selector cell = right-aligned in `main_bottom`, width
  `layout::BARS_WIDTH` (100), height `main_top.height()` (42), vertically centred in `main_bottom`.
- **BARS-style selector (`ui::arrow_selector`):** `ArrowLayout { up, down, display }` from a cell: two stacked arrow
  keys on the left (each `24 × ((height - 2)/2)` design, gap 2) and a value well on the right, all cell height; shared
  by `RANDOM`'s `BARS` and `DEVICE`'s `TRANS` selector. `TRANS` well paints signed semitones left and `TRANS`
  right-aligned dim (`+0` dim at zero, accent otherwise, matching today's readout).
- **DRUMS:** no `DEVICE`/`PATTERN`/`RANDOM` sections and the drum face's own layout unchanged.

## Code reuse and removals

- Create `ui::section_box` (section geometry + cell split) and `ui::arrow_selector` (arrow layout/paint/tips used by
  BARS and TRANS).
- Create `ui::pattern_box` (`PatternBoxLayout { outer, heading, clear, reset, octave_down, octave_readout, octave_up,
  shuffle, reverse }`, `layout(&PanelLayout, DeviceKind)`, `draw(...)`) and `ui::device_box`
  (`DeviceBoxLayout { outer, heading, patch, top_keys: Vec<Rect> or cells(count), trans_selector, ... }`,
  `layout(&PanelLayout, DeviceKind)`, `draw(...)` for border/title/trans selector, with face panels drawing their own
  heading/keys into its rects).
- Refactor `ui::random_box` to build on `section_box`/`arrow_selector`, `RESET` leaves `random_box` for `pattern_box`.
- Replace the old performance-band middle pieces: remove `ui::perform` (left cluster) and `ui::row_perform`'s left
  cluster/knob drawing; remove `layout::perform_cells`/`patch_cell`; `row_perform::draw` (or a renamed section-row
  helper) draws the three box frames/controls, panels draw their face content into `device_box` cells. Existing
  public cell helpers (`stretch_cell`, `quality_cell`, `heading_cell`, `repitch_rect`, `restart_rect`,
  `reset_cell` etc.) delegate to the new box layouts so callers/tests ask one place.
- No `_` arm on catalogue enums, no `==` on catalogue enums, no dead `pub fn`, no second hand-kept list; stable egui
  ids for moved controls (new ids only for the duplicated PATTERN reverse `pattern-reverse` and DEVICE transpose
  arrows `device-transpose-up`/`device-transpose-down`; transport ids unchanged).

## State, tips and guide

- No state, save or MIDI-map change: learn targets/bytes unchanged; `TransposeUp`/`TransposeDown` now also sit on the
  DEVICE arrows (and still on the untouched transport row until the follow-up).
- Reuse existing tips (`OctaveDown`, `OctaveUp`, `Clear`, `Shuffle`, `Reverse`, `Stretch`, `Quality`,
  `RePlayerRepitch`, `RePlayerRestart`, `TransposeUp`, `TransposeDown`, `ChopperReset`, patch/sample/break heading
  tips); no new tip control unless wording needs one.
- Guide pages updated for the three boxes, PATTERN contents/placement, CLEAR/RESET spare keys, octave/shuffle/reverse,
  DEVICE contents, BARS-style TRANS arrows, temporary transport-row duplication, and DRUMS unchanged. `check.sh`
  pins/gone guards updated; `help.rs` 64-char budget rechecked and decision recorded; screenshots retaken after the
  player checks the layout, with a new `img/README.md` session line.

## Tests

- `section_box`: three columns match `knob_rows`' ADSR/LFO1/LFO2 x/width at 0.65×/1.0×/1.6×; 312×112 at design;
  heading/spares/main_top/main_bottom insets; `cells` equal split; DRUMS empty.
- `pattern_box`: geometry and fit at 700×400/0.65×/1.0×/1.6×; title `PATTERN`; CLEAR spare and CHOPPER RESET spare
  (not on other faces); OCT-/readout/OCT+ cycle/readout; SHUFFLE dial writes; REVERSE toggles direction/lit; CLEAR
  double-click; learn targets OctaveDown/Up, Swing, Reverse; no box on DRUMS; old transport row still present.
- `device_box`: geometry; title `DEVICE`; patch/sample/break heading button opens the same card (per face);
  STRETCH/QUALITY and REPITCH/RESTART keys work and learn as before; on FM/Juno/TX81Z only heading + trans; on ACID
  only trans; TRANS arrows step transpose and show signed value; well paints `TRANS`; arrows pick/listen learn
  targets and keep ids; no box on DRUMS; transport row unchanged.
- `random_box`: unchanged behaviour with shared geometry; CHOPPER RESET no longer in `random_box` but still reachable
  from PATTERN.
- Guide pins/gone guards and `./docs/guide/check.sh`; cargo gates after every Rust task.
