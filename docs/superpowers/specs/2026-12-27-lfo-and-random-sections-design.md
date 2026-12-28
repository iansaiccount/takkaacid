# The LFO boxes and the RANDOM section — design

## Intent and why

Two face changes the player asked for:

1. **Make the LFO boxes read like the effect boxes.** Each shared LFO box (`LFO1`, `LFO2` on `SAMPLER`,
   `POLYSAMPLER`, `RE-PLAYER`, `CHOPPER`, `FM` and `TX81Z`) currently puts its shape and destination keys in the
   right-hand column and has no on/off control. It should look and behave like an effect row: an `ON`/`OFF` switch on
   the right, the shape (wave) and destination keys moved to the left under the heading like the delay's `FREE`/`PING`
   settings buttons, and the `RATE`, `DEPTH`, `RETRIG` dials across the middle.
2. **Give random/repeat its own section.** The shared `REPEAT RANDOM`, `BARS`, `RANDOM`, `DENSITY` and scale (or
   CHOPPER `AMOUNT`) controls leave the scattered upper/shared rows and move into one bordered box titled `RANDOM`,
   the same width as an LFO box and **two LFO-box heights tall** (2 × 56 = 112 design px). Its top row is `REPEAT
   RANDOM` and `BARS`; its bottom row is the `RANDOM` button — renamed **`NOW`**, meaning "generate a random pattern
   now" — plus `DENSITY` and the scale dial (`AMOUNT` on the CHOPPER). Everything aligns with the adjacent rows.

## Goals

- LFO boxes use the shared effect-row geometry (`boxed::rects`): `SHAPE` and `DEST` keys in the heading's spare cells
  on the left, `RATE`/`DEPTH`/`RETRIG` dials in the middle, and one `ON`/`OFF` key in the right-hand key column
  (`boxed::rects.key`), painted like an effect's `ON` key.
- Add a real LFO on/off state: `Setting.on` (default `true`), `Lfo` off outputs zero modulation while the phase
  keeps free-running (turning it back on resumes), reflected in `SharedState`, saved in `SavedLfo.on` appended after
  `retrigger` (serde default `true`), `SAVE_VERSION` `52 → 53`; old sessions open LFOs on.
- New bordered `RANDOM` section: width = one LFO box (`boxed::column_width`), height = `2 * boxed::BOX_HEIGHT` (112
  design px), anchored right in the performance band; top row `REPEAT RANDOM` + `BARS`, bottom row `NOW` + `DENSITY`
  + scale (CHOPPER `AMOUNT`). Border/title use `boxed` style; `RANDOM` title top-left; `NOW` button replaces the old
  `RANDOM` button face caption; `Shift+R` keeps generating a random pattern now.
- Make the performance band exactly the section's height (112) and align its two internal rows (top 44, gap 6, shared
  62) with the `RANDOM` section's two rows; keep tone dials and all other controls legible and non-overlapping at
  0.65×, 1.0× and 1.6×.
- Update the guide, tips/help text, pinned facts, screenshots and tests so every face describes the new LFO boxes,
  `ON`/`OFF`, the `RANDOM` section, and `NOW`.

## Non-goals

- No audio-engine change to LFO rates/shapes/destinations or randomisation algorithm; `NOW` is the same action as
  `RANDOM` was, and `REPEAT RANDOM`/`BARS`/`DENSITY`/`SCALE`/`AMOUNT` keep their exact behaviours.
- No change to the CHOPPER's `RESET` key's action (it stays in the upper row just left of the new `RANDOM` section).
- No change to the mixer's effect rows, the Juno-106's own `LFO`/`VCF` boxes (no shared LFO controls), the drum face
  controls beyond the shared band-height reflow, or the transport/switch rows.
- No MIDI mapping/template change beyond whatever the player rules for the new LFO `ON`/`OFF` switch (see open ruling).
- No new dependencies, no save format change beyond `SavedLfo.on`, no theme/colour changes.

## Layout

- **Bands:** keep panel height 670 and top/steps/switches/transport bands unchanged; the knob band shrinks from 176 to
  164 design px (tone row 102 + gap 6 + LFO/ADSR box row 56, no slack), and the performance band grows from 98 to 112
  (top row 44 + gap 6 + shared row 62). Layout design pixels become: top `78..134`, knobs `146..310`, perform
  `322..434`, steps `444..524`, switches `536..590`, transport `600..644` (gaps 12,12,10,12,10). `KNOB_BAND_HEIGHT =
  164`, `PERFORM_BAND_HEIGHT = 112`, `PERFORM_TOP_ROW_HEIGHT = 44`, `PERFORM_ROW_HEIGHT = 62`. Existing tones/dials
  keep their sizes through the derived `unit = band_height / KNOB_BAND_HEIGHT` arithmetic; LFO/ADSR boxes fill their
  56 px row exactly.
- **RANDOM box:** `rect = right-aligned in performance band`, width `boxed::column_width(perform.width())` (312 at
  design), height `2 * boxed::BOX_HEIGHT` (112 at design), vertically flush with the performance band. Border uses
  `boxed::outline`, title `RANDOM` in the top-left heading corner (`boxed::heading` style). Inside, aligned to the
  band's two rows:
  - top row: title `RANDOM` at left (~58 design px) at the box's inner top, and `REPEAT RANDOM` key and `BARS`
    stepper on the same inset visual band as an LFO box's dials — `DIAL_INSET` (`PAD + KNOB_DROP` = 7 design px) below
    the box's outer top, `DIAL_BAND_HEIGHT` (`BOX_HEIGHT - 2 * DIAL_INSET` = 42 design px) tall — so the keys clear the
    border like the LFO dials; all inside the box with small padding/gaps and fitted fonts.
  - bottom row (62 high): **right-aligned** from `REPEAT RANDOM`'s left edge to the box's inner right wall, leaving the
    part under the `RANDOM` heading open; three equal cells `NOW` key, `DENSITY` dial, scale dial (or `AMOUNT` on the
    CHOPPER). `NOW` is the same key height as `REPEAT RANDOM` (centred in its bottom-row cell); the dials sit as the
    small face. Its left edge lines up with `REPEAT RANDOM`'s.
  - The existing `RESET` key on the CHOPPER stays outside the box in the upper row, immediately left of it.
- **Shared performance row:** the left cluster (`OCT -`, octave well, `OCT +`, `CLEAR`, `SHUFFLE`) keeps its cells
  and left positions; the right cluster moves into the RANDOM box's bottom row. `Perform` catalogue shrinks to the
  five left-cluster controls; a new `ui::random_box` module owns the box geometry/cells and drawing of its five
  controls (both kinds). The patch/sample/break heading (`layout::patch_cell`) keeps its open middle between the left
  cluster and the RANDOM box (it shifts left as needed, same width/height).
- **LFO boxes:** `layout::knob_rows` maps `LfoControl::Shape` → `box_rects.extras[0]`, `Dest` → `extras[1]`,
  `Rate`/`Depth`/`Retrig` → `knobs[0..2]`, and the ON/OFF key → `box_rects.key` (or a face-only key rect if not
  learnable). `row_lfo` draws title, extras keys (painted with `boxed::paint_key`, same clicking/learn/tip logic as
  before), dials, and the ON/OFF key on the right (ON lit when on, OFF dark); effect-box look.
- **Open ruling (player): LFO ON/OFF MIDI learnability.** Proposed: learnable like the other LFO controls, by
  appending `LfoControl::On` after `Retrig` in `LfoControl::ALL` (existing saved-target control indices 0..4 keep
  their meaning; new index 5 pinned), target kind Toggle, shipped templates unchanged (none bind LFO controls
  currently). The alternative is face-only like `QUALITY` (no `LfoControl` entry, no saved-target byte). This must be
  asked before the ON/OFF key is coded; the plan's Task 3 assumes learnable and records how to take the face-only
  branch if the player says no.

## State and save

- `acid-core::lfo::Setting` gains `on: bool` (default `true`); `Setting::apply_to` passes it; `Lfo` gains `on`, set by
  `set`/`Setting::apply_to`; while off `tick`/`tick_with_rate_offset` still advance phase but return `0.0`, `value()`
  is `0.0`, and `retrigger` reports `0.0`; turning on resumes at the current phase. `Lfo::set` signature adds the flag
  and all `Setting { ... }` literals/tests are updated.
- `SharedState::LfoParams` gains an `AtomicBool` on flag; `get`/`set` include it; add `SharedState::set_lfo_on`/
  `lfo_on` (or read through `lfo(index).on`); `set_lfo` writes it; old defaults on.
- `SavedLfo` appends `on: bool` after `retrigger` with `#[serde(default = "default_true")]`, `SAVE_VERSION = 53`
  migration comment ("**53** appended `SavedLfo::on`; a version-52 document opens LFOs on"); `From<Setting>`/
  `From<&SavedLfo>` include it; persist round-trip/old-document pins updated; all existing LFO save tests still pass.

## Face, tips, help and guide

- `tips::Control::Randomise` title/text become `NOW` ("generate a random pattern now", `Shift+R` unchanged);
  `Density` and `Scale` texts refer to `NOW`; `RepeatRandom`/`ChopperAmount` texts refer to `NOW` where they named
  the old button. New `SamplerLfoOn` tip (title `LFO ON`, text explains on/off, zero modulation while off and phase
  kept running) unless the face-only ruling wants a different caption; `LfoControl::On` label/tip when learnable.
- `help.rs`: add LFO on/off and RANDOM/NOW wording only if the existing 64-char lines can stay inside budget;
  record the decision in Progress; retake `help-card.png` only if lines move.
- Guide pages: `04-the-face.md`, `10-performance-row.md`, `20-reference.md` (LFO control list incl. ON/OFF, RANDOM
  section/NOW/REPEAT RANDOM/BARS cells, learnability per ruling), `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `28-the-fm-machine.md`, `31-the-juno-106.md` (Juno's own LFO unchanged), `32-the-tx81z.md`,
  `35-the-re-player.md`, `36-the-chopper.md` (RANDOM box, now `NOW`, `AMOUNT` in its bottom row, `RESET` outside),
  and any page mentioning the old upper-row placement or `RANDOM` button. Update `docs/guide/check.sh` pins/gone
  guards; retake affected screenshots (`first-sound`, `sampler-face`, `poly-face`, `re-player-face`, `chopper-face`,
  `fm-face`, `juno-face`, `tx81z-face`, `drum-face` for band reflow, `sampler-lfo`, `running`, and `help-card` if
  moved) with `img/README.md` session/rows; verify process cleanup.

## Tests

- Core LFO: `Setting::default().on` true; off LFO tick/value/retrigger zero while phase advances, on resumes; apply_to;
  existing LFO tests updated; save/persist v52 opens ON, v53 round-trips `on` after `retrigger`, field order pinned.
- App state: `lfo_on`/`set_lfo_on` round-trip; LFO boxes draw `ON` lit at launch, toggle `OFF` dark + dirty; shape/dest
  keys moved to left extras and still cycle/learn; dials rates/depths/retrig still work; OFF yields no modulation in a
  sampler/chord sound test and ON resumes.
- RANDOM box: box border matches `boxed::outline` at the derived rect (width = LFO box width, height = 2 × LFO box
  height) on every non-drum face; title `RANDOM` inside; top row `REPEAT RANDOM`/`BARS`, bottom row `NOW`/`DENSITY`/
  scale (CHOPPER `AMOUNT`); `DRUMS` has none; `NOW` click randomises the pattern (same result as old RANDOM), paper
  caption is `NOW`; `REPEAT RANDOM` toggle/learn and `BARS` stepper still work from their new cells; `DENSITY`/scale
  dials still write and publish; CHOPPER `AMOUNT` still learns; CHOPPER `RESET` stays outside/left of the box.
- Layout: update band/height pins (164/112/44/62, performer positions), `perform` catalogue tests (five left-cluster
  controls), patch cell fits between left cluster and RANDOM box, no overlap at 700×400, 0.65×, 1.0×, 1.6×; LFO cells
  inside box; box title/controls fit; existing face layout tests updated.
- Learnability tests per ruling: if learnable, `LfoControl::On` new target/bytes pinned, every exhaustive match in
  `performance.rs` updated, Shipped templates unchanged, live learn click on ON cell picks/listens and CC toggles LFO
  on/off; if face-only, no learn outline/pick and no saved-target byte change.
- Guide pins/gone guards and screenshots; `./docs/guide/check.sh` green; cargo gates green after every Rust task.

## What's left to the builder

Exact intra-box padding/gaps/font-fit constants, `random_box` geometry helper names and whether `row_repeat_random`
is removed or folded into `random_box` plus upper-row helpers, `Perform`/`row_perform` refactor details, `Lfo::set`
signature choice, and the screenshot capture session. The decisions above (effect-style LFO boxes with real on/off,
move Shape/Dest to left extras and ON right; RANDOM box width = LFO box width and height = 2× LFO box height, title
RANDOM, top REPEAT RANDOM+BARS, bottom NOW+DENSITY+scale/AMOUNT; NOW rename; band geometry to 164/112/44/62 keep
tone sizes and bottom bands; SavedLfo.on v53; proposed learnable LFO ON pending player ruling) are this plan's base.
