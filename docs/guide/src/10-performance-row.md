# The performance row

The row between the knobs and the step keys is what you reach for **while the line is running**. Everything on it is safe
to touch mid-bar, and all of it can be heard without stopping.

**Every machine that plays a pattern has this row, in the same place.** The 303, the sampler and the PolySampler draw it on
their bands' bottom row, at the same cells, so it is the acid's row wherever a hand reaches for it. A drum machine is the
exception and has no performance row at all: it has no pattern of pitches to transpose or roll, so its `SHUFFLE` sits in its
own row above the grid. A sampler and a PolySampler have the whole row, and it is in the row's own place on the panel, at
the row's own place on the panel — so `OCT -`, `CLEAR`, `SHUFFLE` and the rest are where your hand left them whichever
machine you are looking at, with `SHUFFLE` in the left cluster and `RANDOM`, density and scale at the right
([`26-the-sampler`](26-the-sampler.md), [`27-the-poly-sampler`](27-the-poly-sampler.md)). Every face leaves the upper row
above it empty; the sampler and FM machine put their `ADSR`, `LFO1` and `LFO2` boxes in the row beneath their tone dials,
and the sampler's patch select sits in the open middle of the shared row.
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

The swing knob, in the left cluster where `RANDOM` used to sit. At zero the steps are even; turned up, the pairs lean — the first of each pair long, the second
short, and the pair still exactly two steps, so the bar is always the same length. It is the one knob on the row you can
sweep and hear immediately, which is why it lives here rather than with the tone knobs.
## `RANDOM`, with its density and its scale

Two knobs and a key at the right of the row:

- **The left knob** prints a percentage: the **density**, one step in two by default. It decides how many of the bar's
  steps sound.
- **The right knob** prints the **scale** it is on, from `CHROM` to `MAJ PEN`, and snaps to one of six faces like the wave
  switch does: chromatic, major, minor, dorian, minor pentatonic, major pentatonic.
- **`RANDOM`** fills the pattern with a fresh line drawn from those two settings. From the keyboard, **`Shift+R`** rerolls it
  with the same density and scale and disarms a pending `CLEAR`.

What it keeps is the point: a reroll throws away the gates and the notes and **keeps each step's accent, slide and
velocity**, so the phrasing you put in survives while the tune changes underneath it. It also guarantees at least one step
sounds, even at zero density — a jump start that lands on silence is not a jump start.

On a **PolySampler** or an **FM** machine, `RANDOM` writes a **chord progression** instead: triads drawn from the scale
dial and voiced smoothly across the bar, with **DENSITY** choosing two, four or eight chords across the bar. The step half
of the pattern is left untouched, and at least one chord always lands. `OCT -` and `OCT +` transpose the notes too, and
`CLEAR` empties them with the steps ([`27-the-poly-sampler`](27-the-poly-sampler.md),
[`28-the-fm-machine`](28-the-fm-machine.md)).

Every roll is a brand-new line, so there is no undo. Save first if what you have is worth keeping.

## The row while the line runs

All three groups work with the transport running, and that is how they are meant to be used: octave the second bar, roll
a new line for the break, nudge the shuffle until the steps sit where you want them. Holding `shift` underlines the
shortcut letter on every button that has one — `CLEAR` (`Shift+C`), `RANDOM` (`Shift+R`) and the transport row's keys
([`15-keyboard`](15-keyboard.md)).
## `CLEAR`

The row's only destructive key, and it asks twice: the first click arms it and the key itself says `CLEAR?`, the second
empties the bar's steps — and on a PolySampler its notes with them; a CHOPPER's resets to the whole break in order
instead (slice 1, slice 2, …). **`Shift+C`** is the same arm-then-clear key from the
keyboard: the first press prints `CLEAR?` and the second empties the bar. An arm goes stale after a couple of seconds, and anything
that changes the pattern — a step, an
octave move, a `RANDOM`, a pattern switch — disarms it, so the second click always means the empty you were just asked about.
[`08-writing-steps`](08-writing-steps.md) covers it beside the step keys, which is where it began.


[`11-the-bank`](11-the-bank.md) is where the patterns live.
