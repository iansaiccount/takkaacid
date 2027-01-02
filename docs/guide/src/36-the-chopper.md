# The chopper

![The CHOPPER's face: the six tone dials and SPEED reading NORM, the effect-style ADSR, LFO1 and LFO2 boxes with their ON switches, the three-box performance band with the break heading reading funky-drummer and the TR selector in the DEVICE box over the SPEED mode and dark HI-Q quality keys, the PATTERN box with COPY and PASTE in its heading spares and its RESET in the third spare, the GRID and OCT selectors in its top row and SHUFFLE, CLEAR and REVERSE in its bottom row, the mini preview above the three boxes, and the RANDOM box (REPEAT RANDOM and BARS on top, NOW, DENSITY and AMOUNT below)](img/chopper-face.png)

A ninth kind of device: **`CHOPPER`** is a breakbeat slicer. It holds one break, cuts it into one section per grid
step, and plays a section when a note reaches the machine. Add one with `+` on the strip and pick `CHOPPER`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it arrives as `CHOPPER n` with no break loaded at all, so it is
silent and its break heading reads `NO BREAK` until you load a break or pick one from the break banks.
A new chopper opens on the whole break in order — slice 1 on cell 1, slice 2 on cell 2, and so on — and `RESET`
(in the `PATTERN` box's heading column beside `CLEAR`) restores that same in-order pattern, so a chopper always has a
playable default.

It is the sampler family with its zone map replaced by a **slice table** and its pitch tracking replaced by a `SPEED`
multiplier, a `SPEED`/`STRETCH` mode key, a `QUALITY` key and the session tempo: the 303's tone dials, the `ADSR` amp envelope, both LFOs,
the shared `ROLL` piano roll, the mixer strip and the two audio effect slots work as they do on a pitched track. There
is no `ZONE`, no patch folder and no key range, and a note never changes the break's pitch.

## The face

The first six cells of the tone row are the 303's dials — `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and
`ACCENT`. The seventh is the **`SPEED`** selector: a well that prints the current detent with a pair of stacked up/down
keys beside it, stepping and wrapping through `HALF`, `NORM` and `DOUBLE`; it launches on `NORM`.
Beneath the tone row sit the three effect-style boxes (`ADSR`, `LFO1` and `LFO2`) with the sampler's captions, including
the LFO dials' `RETRIG`; each LFO box has its shape and destination keys on the left under the heading, `RATE`, `DEPTH`
and `RETRIG` across the middle, and an `ON`/`OFF` switch on the right (`ON` lit at launch; off gives zero modulation while
its phase keeps running, and it is saved with the device, old sessions opening it `ON`). Below the mini preview is the
shared performance row ([`10-performance-row`](10-performance-row.md)): `DEVICE` on the left, `PATTERN` in the middle and
`RANDOM` on the right. The `DEVICE` box's top row holds the break heading at the left and the `TR` transpose selector at the
right; its bottom row holds the `SPEED`/`STRETCH` mode key at the far left — reading `SPEED` when tape-style repitch is on
and `STRETCH` when pitch-preserving stretch is on — with the `QUALITY` key immediately to its right, reading `HI-Q` dark at launch and `LIVE` lit when clicked; the `QUALITY` key chooses the stretch quality and has no effect while `STRETCH` is off.
The `PATTERN` box holds `COPY` and `PASTE` in its heading spares, with the chopper's `RESET` key in the third spare, the
`GRID` and `OCT` selectors in its top row, and `SHUFFLE`, `CLEAR` and `REVERSE` in its bottom row. `RESET` puts the pattern
back to the whole break in order. The bordered `RANDOM` box sits at the right of the band — one LFO box wide and two LFO
boxes high — with `REPEAT RANDOM` and `BARS` in its top row and `NOW`, `DENSITY` and `AMOUNT` in its bottom row (where
other faces keep the `SCALE` picker). There is no `MONO`/`POLY` mode key, no `KEY` toggle and no `FORCE NOW` on a CHOPPER:
its `NOW` always rolls slices, as full as this device's `DENSITY` (50% at launch) says, while `AMOUNT` (25% at launch) sets
how much each `REPEAT RANDOM` roll changes; its slices are not pitched, so the song key leaves its patterns alone. The mini preview and the bottom action row are the roll family's: `ROLL` opens the roll, `NOW` rolls a
fresh pattern of one-cell slice notes (always from the slice
rows, never the scale or a chord), `GRID`, copy and paste all work, and the MIDI effects are not offered on a chopper's
track because its notes are slice triggers, not pitches.

## Slicing

The break's **bar** is the span between its two markers, `START` and `END`, set on the break card below. The grid cuts
that span into one section per grid step: on `1/16` there are sixteen slices, on `1/32` thirty-two, on `1/8T` twelve.
Slice `i` runs from `START + i × span / n` to the next boundary, where `span` is `(END − START)` and `n` is the grid's
steps per bar; the last slice ends at `END`. Every slice is derived from the markers and the grid, so changing the grid,
the markers or the break re-slices at once.

**Slice `i` is MIDI note 36 + i**: slice 0 is C2 (MIDI 36), the next is C#2, and so on up through the grid's slice
count. A note plays its own section and nothing else — it never changes the playback pitch — and a note outside the
slice range is inaudible. Both keyboard notes and roll notes follow the same rule, and the chopper is **polyphonic**:
it shares the sampler's ten-voice pool, so a slice's tail rings past its cell while the next slice starts. A slice's
region ends at the next slice boundary (the last at `END`), the `ADSR` release fades its tail, and there is no loop,
no reverse and no sustain loop.

## `SPEED`, `STRETCH`, `QUALITY` and the tempo

The `SPEED` selector plays the break at one of three absolute rates — `HALF` is `0.5`, `NORM` is `1` and `DOUBLE` is
`2` — and the mode key in the `DEVICE` box's bottom row reads `SPEED` when it is off (the launch state) and `STRETCH` when
it is on. The session tempo is extra: it scales every rate relative to the app's default `130` BPM.

- in **`SPEED`** mode the rates are tape-style repitch: at the default tempo **`HALF`** plays at half speed, an octave
  down, **`NORM`** plays at the break's own speed, the launch detent, and **`DOUBLE`** plays at double speed, an octave
  up; raising the tempo speeds the break up further and raises its pitch, lowering it slows and lowers it;
- in **`STRETCH`** mode the rates are pitch-preserving: **`HALF`** plays a slice over twice the time at the same pitch,
  **`NORM`** plays the break at its own speed and pitch, and **`DOUBLE`** plays it over half the time at the same pitch;
  the tempo also changes duration without changing pitch — raising it shortens each slice — while the `TR` transpose
  selector and the tone `TUNING` dial shift the pitch without changing the duration.

At the default tempo `NORM` plays the break at its own speed, so triggering slice `i` on cell `i` plays the break back
in time. The tone `TUNING` dial and the device's per-device `TR` transpose selector shift the pitch in every
mode, as on the sampler family.

With `STRETCH` off, both `QUALITY` settings play the same tape-style `SPEED` path. With `STRETCH` on, the `QUALITY` key
immediately right of the mode key chooses how the pitch-preserving stretch is done: **`HI-Q`** (the launch default) or
**`LIVE`**. The two are a trade, not one strictly better than the other:

| | `HI-Q` (default) | `LIVE` |
| --- | --- | --- |
| engine | Signalsmith Stretch, spectral, prepared offline | WSOLA granular, per voice in the audio callback |
| sound | best quality; the existing `STRETCH` sound | good live quality; granular on hard transients and extreme rates |
| work | a whole-break render on the UI thread on a break, tempo, `SPEED`, `TUNING` or `TRANS` change; the audio callback reads the prepared samples | the audio callback only, per sounding voice; no UI render and no extra sample copy |
| ready | may fall back to tape speed until the rendering is prepared | immediate: no pre-render and no fallback |
| while sounding | tempo and `SPEED` changes affect the next note; `TUNING`, `TRANS` and the pitch LFO repitch the sounding slice, drifting its duration slightly; automated `TUNING` falls back to tape speed | live tempo, `SPEED`, `TUNING`, `TRANS` and pitch-LFO changes move the slice already sounding; pitch changes leave duration to tempo |
| memory | an extra stretched copy of the break (up to twice the break at `HALF`) | a tiny preallocated per-voice workspace |

`STRETCH` and the `QUALITY` key are sampled at note-on: a sounding slice keeps the mode and quality it was struck with,
and a new note sees the current state.

In `HI-Q`, `SPEED` and the tempo are sampled at note-on too: changing either affects the next note, while `TUNING`,
`TRANS` and the pitch LFO keep acting on the sounding voice as on the sampler family, repitching it and drifting its
duration slightly. The app prepares a pitch-preserving rendering of the whole break for the current `SPEED`, tempo,
`TUNING` and `TRANS` on the fly. Until it is ready — the first note after the mode key is set to `STRETCH`, or right
after the break, the audio rate, the tempo or one of those controls changes — a note falls back to tape speed rather than
going silent. Moving the break's `START` and `END` markers keeps the prepared rendering, changing the tempo or `SPEED`
refreshes it, and switching back to `SPEED` leaves the detent untouched. Automating `TUNING` on a CHOPPER is the one
exception: the prepared rendering follows the dial's manual position, so automating `TUNING` falls back to tape speed.

A `TEMPO` automation lane drives the HI-Q rendering too: while the lane is flat at the playhead the app prepares it at the
lane's BPM, and while the lane is moving — a ramp or a smooth curve between points — it leaves the attached rendering in
place rather than re-rendering every frame, so notes whose tempo no longer matches fall back to tape speed until the lane is
flat again. The `LIVE` engine and `SPEED` mode are unaffected.

In `LIVE`, each struck voice runs the WSOLA stretch engine in the audio callback on the original break, with no
pre-rendered copy and nothing to wait for, so there is no fallback. A slice plays its span at the rate `SPEED` and the
tempo set, at the pitch `TUNING`, `TRANS` and the pitch LFO set; live tempo, `SPEED`, `TUNING`, `TRANS` and pitch-LFO
changes move a slice already sounding, with a `SPEED` or tempo change lengthening or shortening it at the same pitch and
a pitch change leaving its duration to tempo. While `LIVE` is selected the app prepares no `HI-Q` rendering; a rendering
already prepared stays in place, and if the break or a key changed during `LIVE`, switching back to `HI-Q` re-renders on
the next try and notes fall back to tape speed until it is ready.

## `REPEAT RANDOM`, `BARS` and `AMOUNT`

**`REPEAT RANDOM`** is a live mode, off at launch, in the top row of the `RANDOM` box with **`BARS`** beside it. `BARS` is a
small picker whose well shows a whole number from `1` to `16` with the word `BARS` right-aligned inside it; its stacked
up/down keys step one bar at a time and wrap at both ends. **`AMOUNT`** sits in the box's bottom row, next to `NOW` and
`DENSITY`, and says how much each roll changes, from nothing at the left to
everything at the right (it launches at 25%). Every `BARS`-th bar wrap the machine re-rolls the **live** pattern: each step,
with probability `AMOUNT`, gets a fresh coin-flip gate and a random slice from the slice notes, and otherwise keeps its gate
and slice. With `AMOUNT` at zero nothing moves; at the far right every step re-rolls every `BARS` bars; a low amount walks
the pattern gradually every `BARS` bars instead of jumping, and the bars between play unchanged. The rolled slice is always
one of the slices on the grid, never a note outside them; an accent or velocity on a kept note stays with it, and
notes held outside a narrower bar are left alone. From the keyboard, **`Shift+N`** toggles `REPEAT RANDOM` on the focused
device (the drums included).

While on, the re-roll never touches the stored bank pattern: it publishes a new live pattern through the same channel the
`NOW` key uses, which is the pattern the audio callback plays and the one song record and clip automation read. Arm
record in the timeline view ([`30-song-and-timeline`](30-song-and-timeline.md)) to capture the evolution into the
timeline. Turning `REPEAT RANDOM` off stops the roll and commits the evolved pattern into the bank like a hand edit, so
it saves; a re-roll publish registers with the record controller, so `UNDO RECORD` still reaches the pattern before a
pass.

## The break card

The break heading in the `DEVICE` box's top row prints the loaded break's name; `NO BREAK` means nothing has ever been
loaded, and `MISSING` means a saved break file could not be found or decoded (the machine keeps the silence, names the
problem on the status line, and keeps the name so a later save remembers it). Click the heading to open the **break
card**, titled `BREAK`:

- a min/max waveform of the whole break, with a `START` line and an `END` line you drag to set the bar's span directly;
  dragging one keeps it on its side of the other and inside the break;
- the `START` and `END` seconds fields: type a value and press Enter or leave the field; a value that is not a finite
  number from zero to the break's duration is refused with the notice `that is not a time in seconds`; with no break
  loaded both fields read `0.000` and cannot be edited;
- `LOAD`, which opens the sample browser (`CHOOSE A SAMPLE`) on the chopper's break door;
- `BANKS`, which opens the break-bank picker (below);
- `CLOSE`, and `Escape` or a click outside does the same.

The card's changes apply live — there is no draft and no save, and every move re-slices the break at once. `LOAD`
imports the selected file through the same raw door the RE-PLAYER uses: the **whole file** is decoded (there is no
ten-second cut and no 21.8-second refusal), folded to mono at the engine's rate, normalised to a peak of `0.89`, and written
as a mono i16 WAV under `<data>/breaks/<name>.wav`; a name already taken in the store lands beside as `<name>-2`,
while re-importing identical audio reuses the same name in place. Landing a break opens this card on it and marks the
song unsaved. The song keeps only the stored break name, so the original file is not needed after the import, and a
saved break is re-decoded when the song loads and when the audio rate changes; its markers stay in seconds and are
re-clamped to the new break.

## The break-bank picker

`BANKS` in the break card opens **`BREAK BANKS`**, the same synth-bank card the sampler family and the synths use
([`27-the-poly-sampler`](27-the-poly-sampler.md)): a `BANK:` selector over the banks, the chosen bank's breaks in a
paged list with `PREV`, `NEXT` and a `PAGE n / m` readout, `IMPORT BREAK` in the title row and `CLOSE` at the foot.

The banks are nine bundled genres, **eight breaks each** (seventy-two in all), in this order: `Funk`, `Hip-Hop`,
`Jungle/DnB`, `Breakbeat`, `House`, `Techno`, `Dub`, `IDM` and `Rock`; then a `YOUR BREAKS` bank for the WAVs in your
own break store, when there are any. A factory bank is read-only and never written into your store: selecting one of
its breaks loads the bundled audio, its own bar markers and its default `1/16` grid into the machine and marks the
song unsaved, and the saved name resolves back to the bundled bytes on the next load. Factory break names are
reserved, so importing your own file under one lands beside as `-2` instead of shadowing it. `IMPORT BREAK` opens the
sample browser on the break door; the imported break joins `YOUR BREAKS` and its bar spans the whole sample.

All seventy-two factory breaks are **CC0 1.0** sounds from Freesound, resolved to mono 48 kHz and normalised to a peak
of `0.89`; the four classic breaks ship as CC0 recreations rather than the original recordings. The attribution table —
one row per break, with its source page, uploader and licence — is the header comment of `break_banks.rs` in the app
crate.

## Rolling slices

The chopper uses the shared roll, with one difference: its roll offers **only the slice rows** — the grid's
`steps_per_bar()` rows from MIDI 36 upward, labelled with their slice number (`1`, `2`, …) instead of note names — and
roll note on row `i` triggers slice `i`. A step-entered or chord note outside the slice rows is refused with the notice
`the CHOPPER's roll offers only its slice notes`, while a drag or an arrow clamps onto the nearest slice row; the
`LEN` selector, the `NOTE LEN` field, the
continuation marker and the long-note rules work as on every other roll face
([`35-the-re-player`](35-the-re-player.md#rolling-notes-past-the-bar)), except that the song key never marks its slice rows —
there are no pitched in-key rows here. A note held past the bar suppresses its own
next start while it still runs, so a slice held across the loop is not struck again at its own column.

## Learning

`STRETCH`, `SPEED`, `REPEAT RANDOM` and `AMOUNT` are learnable as device-scoped targets: `STRETCH` and `REPEAT RANDOM`
are toggles, `SPEED` takes a CC as a three-detent selector with pickup, and `AMOUNT` is a dial. The rest of the `RANDOM`
box is learnable too: `BARS` is a selector over `1`–`16` with pickup, `DENSITY` is a dial with pickup and `NOW` is a
trigger that re-chops the bound chopper's live pattern at once from its own `DENSITY`. `REPEAT RANDOM` teaches the shared
`REPEAT RANDOM` target, and an older saved chopper binding still applies under the distinct `CHOPPER REPEAT` label in the
mapping browser. The two shared LFO boxes' six controls are learnable as on the sampler, including the `ON`/`OFF` toggle
appended after `RETRIG` at saved-target index 5. The shipped controller
templates do not map the new controls, so teach them with `LEARN`
([`14-midi`](14-midi.md)). `RESET` is not learnable, and neither are the break
heading, the break card, the break-bank picker or the face-only `QUALITY` key; there is no `MONO`/`POLY` mode key on this
face.

## What a session keeps

The session file holds each chopper's break name, its `START` and `END` markers, its `SPEED`, its `STRETCH` key, its
`QUALITY` key, its `DENSITY`, its `REPEAT RANDOM` key, `BARS` and `AMOUNT`, and its two LFOs (including each LFO's `ON`/`OFF` switch, old
sessions opening both on), with its kind and the rest of the
device's settings. A session saved before the `QUALITY` key existed opens on `HI-Q`. A missing break at load leaves
the device silent with `MISSING` on its heading; the other machines in the rack and the chopper's own pattern are
untouched.
