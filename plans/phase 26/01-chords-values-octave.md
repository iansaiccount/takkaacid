# Phase 26 — chord progressions, knob values and octave readout

## What is wrong today

- `RANDOM` on a roll machine calls `randomise::randomised_notes`, which scatters length-one notes at random from the
  density and scale. On a PolySampler or FM machine a player wants a playable chord progression, not a melody of clicks.
- Knobs have tooltips that explain what they do but never say what they are currently set to: VOLUME, `ALGO`, `ZONE`,
  `RESONANCE`, `CUT OFF`, LFO rate/depth/retrigger, drum dials, mixer knobs and faders are all guesses from pointer angle.
- `OCT -` and `OCT +` sit side by side with no readout between them; the `TRANS -`/`TRANS +` pair has a value well.

## Design

### Chord progressions for roll machines

- Replace `randomise::randomised_notes` with `randomise::randomised_chords`, called only when `state.showing_kind().has_roll()`
  (PolySampler and FM). Step faces keep `randomised` unchanged.
- Scale owns chord spelling: add `Scale::harmony_members()` (the scale's own members; Chromatic borrows Major so triads
  stay tonal) and build triads by stacking scale degrees `[0, 2, 4]` (adding a seventh `[0, 2, 4, 6]` on some chords? —
  keep triads for phase one so every chord is clean and readable). Chord roots come from a small catalogue of classic
  progressions (I–V–vi–IV, I–IV–V–I, I–vi–IV–V, ii–V–I–vi, etc.), extended/repeated for longer bars and reduced to a
  cadence for two chords. Degrees wrap modulo the harmony pool.
- `density` chooses how many chords fill the bar: sparse (`< 1/3`) gives two long chords, middle gives four chords, dense
  (`>= 2/3`) gives eight chords, with whole-cell starts/lengths distributed over the bar (12, 16 or 32 cells). Every chord
  lasts at least one cell and chords are contiguous from column 0 to the bar end.
- Voice-leading: each chord is voiced in a register around middle C (MIDI 36..55) and the inversion/octave shift closest to
  the previous chord's centre is chosen, so progressions move smoothly instead of jumping. Every note is in range and in
  the chosen scale, velocity is `DEFAULT_VELOCITY`, unaccented, and the step half of the pattern is untouched. Notes held
  outside a narrower bar stay. At least one chord always lands, even at density 0.
- Update the guide (`10-performance-row`, `27-the-poly-sampler`, `28-the-fm-machine`), tips and roll tests.

### Knob value tooltips

- Add `tips::hover_value(response, wants_help, control, value: &str)` and `tips::hover_with_value(..., detail, value)`:
  when help is on, the tooltip gets a `Value: …` line after the control's explanation (before any shortcut), reusing the
  existing detail line mechanism. No string is built when tooltips are off.
- Add `Knob::value_text(position, shared)` (one mapping in `knobs.rs`) with human values:
  `TUNING` in semitones, `CUT OFF` in Hz, `RESONANCE`/`ENV MOD`/`ACCENT` in %, `DECAY` in seconds, `WAVEFORM` by name.
- Add `Control::Volume` (the top-left knob had no tip at all); show volume as a percentage. `ALGO` shows
  `Algorithm 1..32 of 32`; `ZONE` shows `Zone n of m` plus the zone's root and key range; LFO rate/depth show %, retrigger
  shows its steps/`Free`; `SHUFFLE`, `DENSITY` show %; `SCALE` shows its name; drum dials show ms/%/Hz/semitones through
  `Dial::value_text`; mixer `knob_cell` appends a value line for every mixer knob (EQ overridden to dB), and the strip fader,
  master fader and volume knob show %.

### Octave readout

- Add `Perform::OctaveReadout` between `OctaveDown` and `OctaveUp` in the catalogue and left cluster. It is painted with the
  same non-clickable well as the transpose readout, showing the pattern's current octave as a signed number derived from the
  median sounding note (steps for step faces, notes for roll faces; `+0` for silence). Pressing `OCT +`/`OCT -` shifts it by
  one because the pattern itself moves; nothing new is saved.
- Update performance row/help/guide wording.

## Tests

- `ui::randomise` unit tests: determinism/seed/scale/density; every chord has 3 notes sharing a start and a whole-cell
  length; chords tile the bar from 0 to `len()`; notes in scale, audible, default velocity, no accent; step half unchanged;
  held notes outside a narrow bar survive; voice-leading centre moves by a bounded amount; sparse/mid/dense chord counts.
- `tests/poly_sampler_live.rs` and `fm_live`: RANDOM on a roll now writes chords (3 notes per start, lengths >1), still
  leaves steps alone, and FM gets the same behaviour.
- `tests/tips_live.rs`: hover `VOLUME`, `ALGO`, `ZONE`, a tone knob and `SHUFFLE`/`DENSITY` and assert the `Value:` line
  is painted and changes after moving the control; tooltips off suppresses it.
- `tests/perform_live.rs`: octave readout sits between the keys, is not clickable, and follows `OCT +/-`; existing octave
  tests stay green.
- Existing workspace gates and `./docs/guide/check.sh`.

## Tasks

- [x] Chord progressions: `Scale::harmony_members`, `randomised_chords`, tests, row hook, guide/tips.
- [x] Knob value tooltips across faces, volume, mixer, drum, cards; tests.
- [x] Octave readout cell, drawing, tests, guide.
- [x] Gate run and commit.

## Progress

- **Complete.** `RANDOM` on PolySampler/FM calls `randomise::randomised_chords`: classical scale-degree progressions
  (I–V–vi–IV, I–IV–V–I, etc.) with diatonic triads, smooth inversions/voice-leading, density choosing 2/4/8 chords that
  tile the bar, scale-aware (Chromatic borrows Major for tonal triads), keeping steps and held notes outside the bar.
  No allocation on the audio path; pure UI-thread rolling.
- Every knob now passes a `Value:` tooltip line through `tips::hover_value` / `hover_with_value`: tone knobs (Hz, s, %,
  semitones, wave name), VOLUME (new `Control::Volume`), FM `ALGO` (`Algorithm n of 32`), sampler `ZONE` (index, keys,
  root, level), LFO rate/depth/retrigger, perform SHUFFLE/DENSITY/SCALE, drum dials through `Dial::value_text`, and every
  mixer knob/fader/master (EQ in dB, rest %). Tooltips off build no string and show no value line.
- `Perform::OctaveReadout` sits between `OCT -` and `OCT +` as a non-clickable well showing the median sounding note's
  octave as a signed number (`+0` for silence); `OCT +/-` moves it because the pattern moves. Layout cluster test
  adjusted for the extra cell (still clears over 4× the intra-cluster gap).
- Tests added/updated in `ui::randomise`, `poly_sampler_live`, `fm_live`, `tips_live`, `perform_live`; guide pages
  10/20/27/28 and `check.sh` pins updated; five screenshots retaken for the octave well. All gates green;
  branch `phase-26-chords-values`, not pushed.
- **Review fixes (fresh read-only reviewer):** fixed PAN tooltip using the wrong 0..1 range (now signed `-100%..+100%`);
  switched EQ tooltip to `eq::gain_db`; made `hover_value`/`hover_with_value` take lazy closures so tooltips-off builds
  no value string; used note names in ZONE keys; removed the dead `Knob::value_text` shared arg; made octave value
  `Option<i8>` so silence and octave 0 differ; changed density/scale tooltip values to post-knob locals; moved the
  reference paragraphs out of the keyboard table; fixed img README row columns; added tests for note-face octave,
  held-note filtering and drum `Dial::value_text`, plus PAN/EQ unit coverage; renamed the poly roll random test. LFO and
  fader/master value lines are exercised by the same `tips_live` helper path; no separate hover fixture added (cost if
  wrong: a wiring regression in those three would be caught only by the per-widget unit tests/typing).
