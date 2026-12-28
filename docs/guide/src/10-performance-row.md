# The performance row

The row between the knobs and the step keys is what you reach for **while the line is running**. Everything on it is safe
to touch mid-bar, and all of it can be heard without stopping.

**Every machine that plays a pattern has this row, in the same place.** The 303, the sampler, the PolySampler, FM, Juno,
TX81Z, RE-PLAYER and CHOPPER draw it on their bands' bottom row, at the same cells, so it is the acid's row wherever a hand
reaches for it. A drum machine is the exception and has no performance row at all: it has no pattern of pitches to transpose
or roll, so its `SHUFFLE` sits in its own row above the grid, and it has no `RANDOM` box. The shared row itself is in the
same place on every face, with `SHUFFLE` in the left cluster and the bordered `RANDOM` box at the right
([`26-the-sampler`](26-the-sampler.md), [`27-the-poly-sampler`](27-the-poly-sampler.md)).

The band is 112 design px tall: a 44 px upper row for the face's own keys, a 6 px gap, and the 62 px shared row below. The
right of the band holds the **`RANDOM` box** — one LFO box wide and two LFO boxes high (312 × 112 design px), flush with
the band's top, bottom and right wall. Its title `RANDOM` sits in the top-left corner; the top row holds `REPEAT RANDOM`
and its `BARS` picker, inset below the box's top edge and sized on the same visual band as an LFO box's dials (`7` design
px down, `42` design px tall), and its bottom row is right-aligned: **`NOW`** sits under `REPEAT RANDOM` at the same key
height, with the **`DENSITY`** and **scale** dials (`AMOUNT` on a CHOPPER) in equal cells to its right, leaving the part
under the `RANDOM` heading open. The left cluster keeps `OCT -`, the octave well, `OCT +`, `CLEAR` and `SHUFFLE`, and the open middle between
it and the box holds the face's heading (the sampler's patch select, the FM or Juno bank, the RE-PLAYER sample name, the
CHOPPER break name). `DRUMS` has no `RANDOM` box.

The face's own keys sit in the upper row to the left of the box: the RE-PLAYER keeps its `REPITCH`, `RESTART` and
`STRETCH` keys at the left of that row with its `QUALITY` key fourth, and the sampler, PolySampler and CHOPPER put their `STRETCH` key
(or `SPEED`/`STRETCH` mode key) at the far left; the CHOPPER also puts its `QUALITY` key immediately right of that mode key
(`HI-Q` dark at launch, `LIVE` lit), and the sampler and PolySampler put theirs immediately right of their `STRETCH` key
(`LIVE` lit at launch) — these `QUALITY` keys are face-only and not learnable, and `DRUMS` has none — and the CHOPPER puts
its `RESET` key immediately left of the `RANDOM` box. The sampler and FM machine put their `ADSR`, `LFO1` and `LFO2` boxes
in the row beneath their tone dials, and the sampler's patch select sits in the open middle of the shared row. Each shared
LFO box is effect-style: its title inside the top-left corner, the shape and destination keys on the left under the
heading, the `RATE`, `DEPTH` and `RETRIG` dials across the middle, and an `ON`/`OFF` switch on the right (`ON` lit at
launch; off gives zero modulation while the phase keeps running, and turning it back on resumes from the same point). On
the `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` the `STRETCH` key starts dark with tape-style playback; lit, the keyboard sets
pitch while the session tempo sets duration relative to the default `130` BPM, so a 1/16th sample stays a 1/16th at every
tempo. The key reads `TAPE` while it is off at launch and `STRETCH` while it is lit. The `QUALITY` key beside it starts on `LIVE` (lit), the lighter default engine in use; `HI-Q` (dark) is the spectral
engine whose main benefit is strings and pads and which can have a performance hit (more CPU per sounding voice, and
~0.6 MB of spectral workspace reserved per voice even while `LIVE` plays); with `STRETCH` off both play tape, and
`QUALITY` is sampled at note-on, not learnable and saved
([`26-the-sampler`](26-the-sampler.md), [`35-the-re-player`](35-the-re-player.md)).

## `REPEAT RANDOM` and `BARS`

**`REPEAT RANDOM`** is a live mode, off at launch, in the top row of the `RANDOM` box on every machine except `DRUMS`.
**`BARS`** sits beside it in the same row: a small picker whose value well shows a whole number from `1` to `16` with the
word `BARS` right-aligned inside it; its stacked up/down keys step one bar at a time and wrap between 1 and 16. From the
keyboard, **`Shift+N`** toggles `REPEAT RANDOM` on the focused non-drum device.

Every `BARS`-th bar wrap, `REPEAT RANDOM` rolls the **live** pattern and the bars in between play unchanged:

- On the 303, the sampler, the PolySampler, FM, Juno, TX81Z and RE-PLAYER it draws a fresh pattern from the same `DENSITY`
  and `SCALE` dials `NOW` uses — a step line on the 303 and sampler, a chord progression on the roll faces.
- On the CHOPPER it re-chops the slice triggers with **`AMOUNT`**: each step, with probability `AMOUNT`, gets a fresh
  coin-flip gate and a random slice from the slice notes, and otherwise keeps its gate and slice. `AMOUNT` at zero moves
  nothing; at the far right every step re-rolls every `BARS` bars. The chopper's `RESET` key sits outside the `RANDOM` box,
  immediately to its left in the upper row, and restores the whole break in order, with the `SPEED`/`STRETCH` mode key at
  the far left of that row and its `QUALITY` key beside it.

While `REPEAT RANDOM` is on the stored bank pattern is never touched: the roll publishes a new live pattern through the
same channel `NOW` uses, which is what the audio callback plays and what song record and clip automation read. Turning
`REPEAT RANDOM` off stops the roll and commits the evolved pattern into the bank like a hand edit, so it saves; a re-roll
publish registers with the record controller, so `UNDO RECORD` still reaches the pattern before a pass. Arming record on
the song timeline ([`30-song-and-timeline`](30-song-and-timeline.md)) captures the evolution into the timeline.

## `OCT -` and `OCT +`

Transpose the whole pattern an octave down or up. This is not a temporary shift: the notes themselves are rewritten, so
the song name turns amber and a save keeps the new register. While the line runs, the steps you have not reached yet play in the
new octave; a step already triggered keeps the note it played.

Between `OCT -` and `OCT +` a small non-clickable well shows the pattern's current octave as a signed number (`+0` for
silence); it moves by one each time the keys transpose the pattern.

Neither key stops at the edge of the range. Walk a line far enough up or down and its notes fall outside what the voice
can play: those steps go quiet, because a note the instrument cannot sound is a rest. `OCT -` the same number of times
brings them back.

## `SHUFFLE`

The swing knob, in the left cluster. At zero the steps are even; turned up, the pairs lean — the first of each pair long, the second
short, and the pair still exactly two steps, so the bar is always the same length. It is the one knob on the row you can
sweep and hear immediately, which is why it lives here rather than with the tone knobs.

## `NOW`, with its DENSITY and its SCALE

The bottom row of the `RANDOM` box is right-aligned: **`NOW`** on the left under `REPEAT RANDOM`, at the same key
height, then the **density** dial and the **scale** dial in equal cells to its right.

- **`NOW`** fills the pattern with a fresh line drawn from those two settings. It is the old `RANDOM` button with a new caption.
  From the keyboard, **`Shift+R`** rerolls it with the same density and scale and disarms a pending `CLEAR`.
- **The middle dial** prints a percentage: the **density**, one step in two by default. It decides how many of the bar's
  steps sound (or, on a CHOPPER, how full the fresh slice pattern is when `NOW` is pressed).
- **The right dial** prints the **scale** it is on, from `CHROM` to `MAJ PEN`, and snaps to one of six faces like the wave
  switch does: chromatic, major, minor, dorian, minor pentatonic, major pentatonic. On a **CHOPPER** this cell holds the
  `AMOUNT` dial instead, because its slices are not scale-based.

What `NOW` keeps is the point: a reroll throws away the gates and the notes and **keeps each step's accent, slide and
velocity**, so the phrasing you put in survives while the tune changes underneath it. It also guarantees at least one step
sounds, even at zero density — a jump start that lands on silence is not a jump start.

On a **PolySampler**, **FM**, **Juno**, **TX81Z** or **RE-PLAYER**, `NOW` writes a **chord progression** instead: triads
drawn from the scale dial and voiced smoothly across the bar, with **DENSITY** choosing two, four or eight chords across
the bar. The step half of the pattern is left untouched, and at least one chord always lands. `OCT -` and `OCT +`
transpose the notes too, and `CLEAR` empties them with the steps
([`27-the-poly-sampler`](27-the-poly-sampler.md), [`28-the-fm-machine`](28-the-fm-machine.md)).

A CHOPPER's `NOW` writes one-cell slice notes instead, drawn only from the slice rows ([`36-the-chopper`](36-the-chopper.md)).
Every roll is a brand-new line, so there is no undo. Save first if what you have is worth keeping.

## The row while the line runs

All three groups work with the transport running, and that is how they are meant to be used: octave the second bar, roll
a new line for the break, nudge the shuffle until the steps sit where you want them. Holding `shift` reveals the
shortcut letter on every button that has one — underlined where the caption contains it, appended where it does not, as
`NOW R` on `NOW` — `CLEAR` (`Shift+C`), `NOW` (`Shift+R`), `REPEAT RANDOM` (`Shift+N`) and the transport row's keys
([`15-keyboard`](15-keyboard.md)).

## `CLEAR`

The row's only destructive key, and it asks twice: the first click arms it and the key itself says `CLEAR?`, the second
empties the bar's steps — and on a PolySampler its notes with them. **`Shift+C`** is the same arm-then-clear key from the
keyboard: the first press prints `CLEAR?` and the second empties the bar. An arm goes stale after a couple of seconds, and anything
that changes the pattern — a step, an octave move, a `NOW`, a pattern switch — disarms it, so the second click always means
the empty you were just asked about. [`08-writing-steps`](08-writing-steps.md) covers it beside the step keys, which is where
it began.

[`11-the-bank`](11-the-bank.md) is where the patterns live.
