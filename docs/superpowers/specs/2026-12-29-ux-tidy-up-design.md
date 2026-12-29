# UX tidy-up — bottom transport rows, PATTERN box actions, scale picker, and the drum face — design

## Intent and why

One UX round, one branch (`ux-tidy-up`), one PR. The player wants the face's bottom two rows (`switches` + `transport`)
right-sized and the redundant controls removed, the `RANDOM` box's scale turned into a real arrow picker, the `PATTERN`
box to carry `COPY`/`PASTE` and the row to carry `CLEAR` beside `REVERSE`, and the drum machine brought up to the
other faces' performance boxes (`DEVICE`, `PATTERN`, `RANDOM`) with its own `SWAP` mode, kit picker and working `STEP`.

The player's rulings in the design conversation:

- `COPY` and `PASTE` are duplicated into the `PATTERN` box bottom-left spare keys; `CLEAR` moves next to `REVERSE`
  (which narrows a little) and `SHUFFLE` moves left so the dial's left edge aligns with the `GRID` selector's left edge.
- The old `switches` and `transport` rows are replaced by one smaller bottom button row with the full list
  `BANKS`, `SAVE`, `MIX`, `ROLL`, `STEP`, `LEARN`, `SONG` on every device, greyed out when irrelevant.
- The scale dial in the `RANDOM` box becomes a two-arrow + value-well picker, with the existing six scales plus a bunch
  of useful scales appended.
- The drums column: `OCT` is omitted from the drum `PATTERN` box (`GRID` takes its top row); `SHUFFLE` moves out of the
  dial row into `PATTERN`; the drum `DEVICE` box gains a kit picker and keeps the `TR` selector; the filter becomes
  an arrow picker; `RANDOM` drops `SCALE` for a `SWAP` mode key with a `RESET` key at the bottom-left of the box;
  `REPEAT RANDOM`, `NOW` and drum hit rolls are wired; and `STEP` works on drums.
- `SWAP` semantics (player accepted our calls):
  - With `SWAP` on, `NOW` and each `REPEAT RANDOM` bar changeover reshuffle the drum voice mapping instead of rolling
    the hit masks; with `SWAP` off they roll drum hits at `DENSITY`.
  - A swap is a random **permutation** of the 16 trigger rows → played voices; `DENSITY` is unused in `SWAP` mode, and its dial is greyed/disabled while `SWAP` is lit.
  - The mapping is performance state: not saved, persists until `RESET` or a song/device load; `RESET` restores
    identity and leaves `SWAP` as set.
  - The grid row **labels change** to the mapped voice's label; the mapping applies to every hit (sequenced step,
    `HIT`, live MIDI), and the selected row's dials/filter/mute resolve the voice it now plays.
  - `SWAP` and `RESET` are MIDI-learnable like the other `RANDOM` controls, with shipped templates unchanged; the
    kit picker is non-learnable like the other patch/sample/break heading buttons.
- `STEP` on drums: with `STEP` lit (or Shift held, the same `editing` rule as the other faces), a GM drum MIDI note
  writes that voice into the selected step (hard velocity accents) and on release walks to the next step; `STEP` off
  plays live notes as before. Computer keys stay MIDI-only for drums.
- The drum step sequencer beyond that rule is to be revisited later; it is added to `plans/future/wishlist.md`.

## Goals

### Layout and the bottom rows

- Keep the panel at **980 × 670 design px**. Remove the `switches` band (old 54 px) and `transport` band (old 44 px)
  and replace them with one **bottom action band**: full content width (`16..964` design x), **32 design px tall**,
  bottom-aligned at the old band bottom (y `617..649`), ending at 649 so the frame and bottom screws are cleared.
- `PanelLayout` loses `switches`/`transport` and gains `actions` (the 32 px band); `layout` has five bands (top, knobs,
  perform, steps, actions) and keeps `steps` at `449..529` for the non-drum faces. The 88 px between the step band and
  the action row on non-drum faces is left clear this round (a later layout pass can tighten the panel height).
- Drum view: the three boxes take the old bottom-row region above the action row. Add
  `layout::drum_boxes(l) -> Rect`: content width, 112 design px tall, bottom = `l.actions.top() - 6` (`611`), top
  `499` (y `499..611`). The drum grid ends at `drum_boxes.top() - 10` (`489`) instead of `l.steps.bottom()` (`529`):
  the drum grid loses 40 design px (≈303 → ≈263 px tall; a 0.65× cell is ≈8.5 px, still above the 8 px hit floor).
  Dials and the dial band are unchanged (`58.8 px` dials).
- The bottom action row is a new catalogue (`ui::bottom_row` or a rewritten `ui::switches`) with exactly seven actions
  in left-to-right order: `BANKS`, `SAVE`, `MIX`, `ROLL`, `STEP`, `LEARN`, `SONG`. Every one is drawn on every face;
  an action that does nothing on the current kind is drawn disabled/greyed (`transport::transport_button_disabled`
  style) with no click and no learn pick. `ROLL` is disabled when `!kind.has_roll()` (ACID, SAMPLER, DRUMS); every
  other action is enabled on every kind (including `STEP` on DRUMS). Seven equal cells across 948 px are ~130 design px
  each; keys are 32 design px high with the smaller key scale, fitted captions and the existing mnemonic reveals.
- Delete the old `ui::row_transport` drawing and `transport::Cell` catalogue; keep `transport`'s request/apply
  helpers. Delete `BANK`, `PATTERN`, `COPY`, `PASTE` from the old switches catalogue (engravings, duplicated/moved
  controls). `SONG` now has a visible button in the bottom row (no new shortcut needed).

### `PATTERN` box

- Heading spare keys move: `copy` = `spares[0]`, `paste` = `spares[1]`, CHOPPER `reset` = `spares[2]` (was
  `spares[1]`); all other faces leave `spares[2]` empty.
- `COPY` and `PASTE` draw in the spare-key geometry (26.6 × 14 design px at 1×) with stable ids `copy-pattern` and
  `paste-pattern`; `COPY` keeps its "holding this pattern" inner collar and `copied <slot>` notice, `PASTE` is
  disabled (`transport_button_disabled` grey) while `clipboard_has_pattern` is false and otherwise sends
  `ViewportCommand::RequestPaste`; tips `Control::Copy`/`Control::Paste`. The existing clipboard encode/cache logic
  moves out of `ui/mod.rs` into `pattern_box` (or a helper it calls).
- Bottom row (`main_bottom`, 208.2 × 62 design px at 1×):
  - `SHUFFLE` dial cell is a 42 design-px wide strip at `main_bottom.left()`, so the 42 px dial face's left edge is at
    `main_bottom.left()`, exactly the `GRID` selector's left edge (`main_top.left()`); its caption sits under the dial.
  - `CLEAR` and `REVERSE` share the remaining width in two equal keys with a 6 px gap (`(208.2 - 42 - 6 - 6)/2 =
    77.1` design px each), each 42 design px tall and vertically centred in the row; order left-to-right: `CLEAR`,
    `REVERSE`. `REVERSE` shrinks from ~101 px to ~77 px. `CLEAR` keeps its two-click arm and id `clear-pattern`;
    `REVERSE` keeps `pattern-reverse`, learn target `Reverse` and lit state.
- Top row: unchanged two-cell `GRID` selector (left) and `OCT` selector (right) on all non-drum faces; on DRUMS the
  `GRID` selector spans the full `main_top` width and there is no `OCT` selector (`octave_*` rects `Rect::NOTHING`).
- `PatternBoxLayout` gains `copy`, `paste`; `reset` stays (CHOPPER only); `octave_*` empty on DRUMS; `grid_selector`
  full top row on DRUMS.
- On DRUMS the `PATTERN` box holds, explicitly: top row the full-width `GRID` selector; bottom row `SHUFFLE`, `CLEAR`,
  `REVERSE`; heading spares `COPY`, `PASTE`; no `OCT` and no `RESET` (CHOPPER-only). `COPY`, `PASTE`, `CLEAR` and
  `REVERSE` all work with the drum hit masks: the clipboard `Pattern` already carries `hits`/`accents`, `CLEAR` empties
  the grid, `REVERSE` toggles this device's direction, and `SHUFFLE` keeps writing `shared.swing`.

### `RANDOM` box — scale picker and new scales

- The scale is no longer a dial. On every face that has a scale (`Acid`, `Sampler`, `PolySampler`, `Fm`, `Junior`,
  `Texzy`, `RePlayer`, `Ceazy`, `Corgy`) the bottom-right cell holds a standard **arrow selector** in a 42 design-px
  high rect vertically centred in the cell (same height as `BARS`/`GRID`/`OCT`/`TR`), full cell width: two stacked
  arrows and a value well showing the scale's short name left and the dim caption `SCALE` right. Up/down step one entry
  through `Scale::ALL`, wrapping ends. Stable new ids `random-scale-up`, `random-scale-down`, `random-scale-display`.
  Keep `RandomBoxControl::Scale` as the learn target (arrows pick it in learn mode; outline around the selector); MIDI
  CC pickup sets the index and MIDI note steps to the next entry using the catalogue length, automatically covering the
  bigger list. Remove the dial's transient position plumbing: `PanelState::scale_knob`, `scale_position`,
  `scale_from_position`, and the `snap_to_detent` use in `random_box`.
- `Scale::ALL` appends ten scales after the existing six, preserving saved indices 0..5 exactly:

  | index | variant | caption | semitones |
  | --- | --- | --- | --- |
  | 0 | Chromatic | `CHROM` | 0..11 |
  | 1 | Major | `MAJOR` | 0 2 4 5 7 9 11 |
  | 2 | Minor | `MINOR` | 0 2 3 5 7 8 10 |
  | 3 | Dorian | `DORIAN` | 0 2 3 5 7 9 10 |
  | 4 | MinorPentatonic | `MIN PEN` | 0 3 5 7 10 |
  | 5 | MajorPentatonic | `MAJ PEN` | 0 2 4 7 9 |
  | 6 | Phrygian | `PHRYG` | 0 1 3 5 7 8 10 |
  | 7 | Lydian | `LYDIAN` | 0 2 4 6 7 9 11 |
  | 8 | Mixolydian | `MIXO` | 0 2 4 5 7 9 10 |
  | 9 | Locrian | `LOCRIAN` | 0 1 3 5 6 8 10 |
  | 10 | HarmonicMinor | `HARMIN` | 0 2 3 5 7 8 11 |
  | 11 | MelodicMinor | `MELMIN` | 0 2 3 5 7 9 11 |
  | 12 | PhrygianDominant | `PHR DOM` | 0 1 4 5 7 8 10 |
  | 13 | Blues | `BLUES` | 0 3 5 6 7 10 |
  | 14 | WholeTone | `WHOLE` | 0 2 4 6 8 10 |
  | 15 | HalfWholeDiminished | `DIMIN` | 0 1 3 4 6 7 9 10 |

  Captions stay ASCII, distinct and ≤ 7 characters; members start on 0, ascend and stay under 12. `harmony_members`
  is written out for every variant: `Chromatic` borrows `Major`; every other scale uses its own members (chord triads
  from every other degree work for the 5/6/8-note scales). The saved scale byte range becomes 0..15; existing files
  keep their meaning; `Scale::from_index` continues clamping.

### `RANDOM` box — drum `SWAP`, `RESET`, hit roll

- Drum `RANDOM` (`RandomBoxLayout` on `Drums`): top row `REPEAT RANDOM` + `BARS` unchanged; bottom row `NOW` (42-high
  key), `DENSITY` dial, and a **`SWAP`** key in the old scale cell (42-high key, same geometry as `NOW`, lit while
  swap mode is on). No scale dial/picker and no `POLY`/`MONO` mode key. A small **`RESET`** key sits at the bottom-left
  of the heading column using the existing `boxed::spare_key` geometry (the same slot the chord faces' mode key uses).
- While `SWAP` is lit, the drum `DENSITY` dial is drawn disabled: dimmed face/caption and face drag, click and wheel
  ignored (its stored value is kept and the dial returns to normal when `SWAP` turns off); learned/CC writes still
  update the stored density. This is a drawing/input treatment on the existing dial, not a new learn state.
- `SWAP` is a device-scoped runtime mode (`SharedState::drum_swap_mode: AtomicBool`, default off, not saved, toggling
  does not dirty). `NOW` and `REPEAT RANDOM`'s per-bar roll check it:
  - `SWAP` on: shuffle the device's mapping to a fresh random permutation (16 trigger rows → 16 voices, no duplicates)
    and leave the pattern untouched; `DENSITY` has no effect; the pattern is not marked dirty.
  - `SWAP` off: roll the drum hit masks at `DENSITY` (below) and publish the pattern (dirty); `REPEAT RANDOM` keeps its
    existing bar-cadence and commit-on-off behaviour.
- `RESET` (click or learned trigger) sets the mapping to identity, leaves `SWAP` mode as set, and does not dirty.
- Drum mapping: per-device `[Drum; 16]` where entry `i` is the **voice played when trigger row `i` fires**. Packed
  into `SharedState::drum_swap: AtomicU64` (four bits per entry, `u64` exact for 16 entries) with identity default;
  helpers on `SharedState` to read/write/reset it. Not saved; reset to identity on a new song/device load.
- Audio: `acid_core::drums::DrumMachine` holds the mapping (default identity), set by the renderer's `service_drums`
  from the atomic once per block (`Drums::set_mapping`). `DrumMachine::hit(trigger)` resolves
  `target = mapping[trigger.index()]` and plays `target`'s kit voice, voice slot, choke group, tuning and accent —
  so sequenced steps, drum `HIT`/audition and GM MIDI notes all follow the mapping consistently. Mute mask remains
  over target voice bits.
- Face with a mapping: grid row `i` paints `mapping[i].label()` (so KICK can read `CHH` or `CONG`), with the same
  row index, selection highlight, hit bits and step cells; the selected row's dials, filter and mute resolve and edit
  the mapped voice (its kit voice, filter and mute bit), and `HIT` / live MIDI play the mapped voice. `drum_voice`
  continues to name the selected row so the grid highlight and `DrumVoice` selector stay anchored to the row; resolved
  voice reads/writes go through the mapping. `DrumDial`/`DrumVoiceMute` performance targets act on the selected row's
  mapped voice.
- Drum hit roll (`randomise::randomised_hits(pattern, seed, density)`): for every step in the bar and every one of the
  16 voices, strike the cell with probability `density` (1000-tick resolution like `randomised`); preserve each
  surviving hit's accent bit from before (new hits are plain; accents on cleared hits are cleared); preserve the
  303 note fields and steps outside the bar; guarantee at least one hit (plain Kick at step 0 when none landed);
  set `on = hits != 0` on the rolled bar steps. Deterministic by seed. Density 0 → one guaranteed hit; 1 → every
  voice on every step.
- Wire `RollFace` for drums: add `RollFace::Hits` (Drums returns it instead of `NoBox`) and update every exhaustive
  match (`DeviceKind::roll_face`, `actions::roll_for`, `repeat_random::Runner` pump/Roll, randomise tips, random box
  hints). `repeat_random::Runner` now pumps drums: on a bar wrap every `BARS`, with `SWAP` off it regenerates hit
  masks and publishes/commits as other faces do; with `SWAP` on it reshuffles the device's mapping instead and leaves
  the pattern alone (no commit). `actions::randomise`/`randomise_shared` and a learned `NOW` trigger take the same
  swap-vs-hits branch on a drum device.

### `DEVICE` box on drums and the filter picker

- Drum `DEVICE` box: top row has the kit picker in the `patch` cell left (same `DeviceBoxLayout::patch` rectangle as
  other faces' patch/sample/break heading button) showing the current kit name and opening the kit browser
  (`kits::open`); right side keeps the `TR` transpose selector (`TR` well, arrows ±1 semitone, learn targets
  `TransposeUp`/`TransposeDown` unchanged). No bottom-row keys on drums. The kit picker is non-learnable and uses the
  `Control::DeviceKit` tip. The device card's `KIT` row remains.
- Filter picker in the drum dial row: replace the three-way `LP`/`BP`/`HP` key with the standard **arrow selector** in
  a 42 design-px high rect vertically centred in the filter cell (full cell width): stacked up/down arrows wrap
  `FilterKind::ALL` (`LP` → `BP` → `HP` → `LP`) and a value well shows the current label left and dim caption `FLT`
  right. New ids `drum-filter-up`, `drum-filter-down`, `drum-filter-display`. Learn target stays `DrumFilter` (arrows
  pick it in learn mode; outline around the selector); the `L`/`B`/`P` face keys keep pressing the three sides and
  their letters stay in the tooltip. `DrumKey` loses `Shuffle` (moved to `PATTERN`) and keeps `[Filter, Hit]`;
  `dial_cells` is `Knob::ALL.len() + DrumKey::ALL.len()` = 9 cells; dial diameter stays ~58.8 px.

### `STEP` on drums

- In the panel's waiting-note drain, add the `DeviceKind::Drums` arm: while `editing` (`state.step_mode || Shift`
  held, cards modal as everywhere), a MIDI note-on whose note is a GM drum note (`Drum::from_midi_note`) writes
  `pattern.steps[selected].hit(drum, accented)` (accent from the velocity threshold `midi::message::is_accent`) into
  the selected step, updates the mirror, marks dirty and disarms `CLEAR`. The drum walk is on release, as the player
  ruled: track the pending drum step-entry note and, on its note-off while `STEP` is lit, walk the selection forward
  (`selection::walk`). The 303's documented key-down-writes/key-up-walks rule is kept by its computer-keyboard path;
  its MIDI drain currently walks on note-on and is left unchanged this round.
  Unknown MIDI notes are ignored; note-ons while not editing still just play live as today; computer keyboard keys do
  not become drum pads. `STEP` in the new bottom row is enabled on drums and reflects `state.step_mode`.

### State, learn targets, save file

- No `SavedState` schema change and no `SAVE_VERSION` bump: mapping, `SWAP` mode and the swapped labels are runtime
  performance state; scale index keeps its existing `SavedRandom::scale` byte and existing values 0..5 keep their
  meaning; the new scales are indices 6..15.
- `RandomBoxControl` gains two variants appended after `Mode`: `Swap` (label `SWAP`, toggle) and `SwapReset` (label
  `SWAP RESET`, trigger), so existing saved-target bytes 0..5 do not move. Both are device-scoped
  `PerformanceTarget::RandomBox` targets in `MappingSection::Pattern`; on non-drum devices they are inert (the face
  does not draw them). Shipped mapping templates stay unchanged. `Density`, `RepeatRandom`, `Bars`, `Now` and `Scale`
  targets keep their bytes and behaviour (Scale remains on non-drum faces; drums have no scale control).
- Face controls and learnability recap: the scale picker keeps `RandomBoxControl::Scale`; the kit picker is not
  learnable; the filter picker keeps `DrumFilter`; `SWAP` and `RESET` are learnable as above; `ROLL` disabled in the
  bottom row is not pickable; `STEP` keeps `StepMode` on all faces.

## Non-goals

- No change to the panel's 980 × 670 design size, window size, or screenshot recipe geometry.
- No change to the MIDI controller templates or shipped mappings; no new saved-target schema or save version.
- No change to the other machines' audio engines, randomisers (except adding drum hit roll), LFO/ADSR boxes, mixer,
  timeline, or top strip; no drum sequencer redesign beyond the `STEP` rule above (recorded in the wishlist).
- No change to the drum dial row's dials or their sizes, no per-voice sends, no new kit format.
- No migration of old songs' random settings.

## Tests

- Layout: five bands end at 649; actions band 32 px at `617..649`; all seven actions present and non-overlapping at
  0.65×/1.0×/1.6×; `ROLL` disabled on ACID/SAMPLER/DRUMS and enabled on roll faces; `STEP` enabled on drums; drum
  boxes band `499..611` (112 high, 312 columns) and grid ends at 489; drum grid cell > 8 px at 0.65×; dials stay
  ≥ 58 px; old `row_transport`/`Cell` tests removed or rewritten.
- PATTERN box: copy/paste spares draw and work (copy text, paste enabled only with clipboard payload, CHOPPER reset in
  spare[2]); clear/reverse bottom keys; shuffle dial face left edge equals grid selector left edge at 0.65×/1.0×/1.6×;
  reverse width ~77 px (narrower than before); drums: no octave selector, grid spans top row, shuffle in box, labels and
  actions work.
- RANDOM box: scale picker geometry/ids, arrows wrap across all 16 scales, well shows name + `SCALE`, learn pick and
  CC/note pickup still target `Scale`; scale catalogue tests updated (16 names distinct ASCII ≤ 7, members valid, saved
  indices 0..5 pinned, new entries round-trip, harmony members valid); drums: `SWAP` key toggles mode, `RESET` restores
  identity, no scale drawn; `DENSITY` dimmed and face-inert while `SWAP` lit and normal again off; drum hit roll determinism/density bounds/accent preservation/at-least-one-hit; `NOW` and
  `REPEAT RANDOM` swap vs hits branch; `RESET`/`SWAP` learn targets.
- Drum mapping: engine maps steps, audition and MIDI note to the mapped voice (sample/choke/mute state); panel labels
  follow mapping; dials/filter/mute edit mapped voice; reset returns labels/dials; `SWAP` permutation has no
  duplicates and is deterministic by seed; mapping not saved (no save-version change).
- Filter picker: arrows cycle LP/BP/HP wrapping; well text; L/B/P keys still work; DrumFilter learn target unchanged;
  selected voice filter changes; no shuffle in dial row, 9 cells.
- Kit picker: drum DEVICE box patch cell shows kit name, opens kit browser, no learn pick; transpose still works.
- STEP on drums: MIDI drum note writes hit into selected step with accent; release walks; unknown notes ignored;
  STEP off does not write; mirror/dirty/clear disarm.
- Guide/pins: docs updates and `./docs/guide/check.sh` green; screenshots retaken after the player checks the layout
  with the existing recipe and `img/README.md` rows updated.

## Guide, pins, screenshots

Update `10-performance-row.md`, `09-playing.md`, `22-the-drum-machine.md`, `04-the-face.md`, `15-keyboard.md`, `14-midi.md`,
`20-reference.md` and any page describing the old bottom rows, copy/paste, clear/reverse/shuffle, scale list/picker,
drums filter/shuffle/step, and the new `SWAP`/`RESET`/kit picker; update `docs/guide/check.sh` pins/gone guards for
moved/removed controls and new facts; decide/recheck the help-card budget; retake affected screenshots only after the
player checks the new layout (kill any `takka-acid`/`Xvfb`).

## Files and interfaces (overview)

- `ui/layout.rs`: five bands, `actions` band, `layout::drum_boxes(l)`, remove old switches/transport constants; update
  tests.
- New/rewritten bottom-row module (`ui/bottom_row.rs` or rewritten `ui/switches.rs`): seven-action catalogue, drawing,
  mnemonic/disabled state; remove `ui/row_transport.rs` and `transport::Cell`.
- `ui/pattern_box.rs`: `copy`/`paste` spares, `clear`/`reverse` bottom keys, shuffle strip aligned to grid, drum
  variant; `PatternBoxLayout` fields.
- `ui/random_box.rs`: scale arrow picker, drum `swap`/`reset`/`density`/`now`/`repeat`, no scale on drums;
  `RandomBoxLayout` fields; remove `scale_knob`.
- `ui/device_box.rs`, `ui/section_box.rs`: section-in-band helper; drum `patch` kit picker and `TR`; layout for drums.
- `ui/drum_panel.rs`: boxes call/row, 9-cell dial row, filter arrow picker, mapped labels/dials/mute, grid bottom.
- `ui/row_perform.rs` and face panels: three boxes on every face including drums chosen by band.
- `ui/scale.rs`: appended catalogue; remove position helpers; tests.
- `ui/randomise.rs`: `randomised_hits`, swap permutation helper.
- `acid-core/src/drums.rs`: mapping on `DrumMachine`, `Drums::set_mapping`, mapped `hit`.
- `state.rs`: `drum_swap: AtomicU64`, `drum_swap_mode: AtomicBool`, accessors/reset.
- `audio/renderer.rs`: publish mapping in `service_drums`.
- `actions.rs`, `repeat_random.rs`, `device.rs`: `RollFace::Hits`, drums pump, NOW/repeat branch, step entry, tips.
- `random_control.rs`, `midi/performance.rs`, `persist.rs`, `ui/tips.rs`: new RandomBox controls, drum tips, step/filter
  handling; no save schema/version change.
- `plans/future/wishlist.md`: drum step sequencer revisit entry.

## Risks / calls left to the builder

- The 88 design px of clear face between the non-drum step row and the new action row is a deliberate call for this
  round; the player can ask for a panel-height or step-band change once they see it.
- The drum hit roll's accent rule (keep accent only on hits that survive) and the guaranteed-hit fallback (plain Kick
  on step 0) are our calls; they keep determinism and the never-silent rule.
- Drums retain no computer-keyboard pads; `STEP` entry is MIDI-only as in the player's ruling.
