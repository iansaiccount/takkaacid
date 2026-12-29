# The performance row

The row between the knobs and the step keys is what you reach for **while the line is running**. Everything on it is safe
to touch mid-bar, and all of it can be heard without stopping.

**Every machine that plays a pattern has this row, in the same place.** The 303, the sampler, the PolySampler, FM, JUNIOR,
TEXZY, RE-PLAYER, CHOPPER, CEAZY and CORGY draw the same three bordered sections — **`DEVICE`** on the left, **`PATTERN`** in the middle
and **`RANDOM`** on the right — aligned with the knob band's three boxes (`ADSR`, `LFO1` and `LFO2`), so a control is
where your hand left it whichever of those faces is on the panel. A drum machine is the exception and has none of the three
boxes: its face is unchanged for now and its `SHUFFLE` still sits in its own row above the grid
([`26-the-sampler`](26-the-sampler.md), [`27-the-poly-sampler`](27-the-poly-sampler.md)).

The band is **112 design px** tall and each section is **one LFO box wide and two LFO boxes high (312 × 112 design px)**,
flush with the band. Each title is in its section's top-left corner, the heading column down the left side; the controls
sit in two rows: a top row 42 design px tall inset 7 design px below the box's top edge (the same visual band as an LFO
box's dials), and the 62 px shared row at the bottom.

**`DEVICE`** holds the device's own controls. Its top row carries, on the faces that have one, the patch/sample/break
heading button (the card door: the sampler's or PolySampler's patch name, the FM, JUNIOR, TEXZY, CEAZY or CORGY voice name, the RE-PLAYER's
sample name, the CHOPPER's break name) on the left, and on every non-drum face the BARS-style **transpose selector** at the
right: two stacked arrow keys beside a recessed well showing the signed semitone count (`+0`, `-2`, …) and `TR`. The arrows
step this device's transpose one semitone up or down; they are learnable as the transpose up/down targets. On `ACID` there
is no heading, so only the selector sits there. The bottom row carries the face's own keys in equal cells:
**`STRETCH`** and **`QUALITY`** on `SAMPLER`, `POLYSAMPLER` and `CHOPPER`; **`REPITCH`**, **`RESTART`**, **`STRETCH`** and
**`QUALITY`** (its `QUALITY` key fourth) on `RE-PLAYER`; nothing on `FM`, `JUNIOR`, `TEXZY`, `CEAZY`, `CORGY` and `ACID`. On the pitched sample players the stretch key
starts dark with tape-style playback; lit, the keyboard sets pitch while the session tempo sets duration relative to the
default `130` BPM, so a 1/16th sample stays a 1/16th at every tempo. The key reads `TAPE` while it is off at launch and
`STRETCH` while it is lit. The `QUALITY` key beside it starts on `LIVE` (lit), the lighter default engine in use; `HI-Q`
(dark) is the spectral engine whose main benefit is strings and pads and which can have a performance hit (more CPU per
sounding voice, and ~0.6 MB of spectral workspace reserved per voice even while `LIVE` plays); with `STRETCH` off both play
tape, and `QUALITY` is sampled at note-on, not learnable and saved
([`26-the-sampler`](26-the-sampler.md), [`35-the-re-player`](35-the-re-player.md)). The CHOPPER's mode key reads `SPEED`
while off (the launch state) and `STRETCH` while lit, and the CHOPPER also puts its `QUALITY` key immediately right of that mode key (`HI-Q` dark at launch, `LIVE` lit); these `QUALITY` keys are face-only and not learnable, and `DRUMS` has none.

**`PATTERN`** holds the pattern's own controls. In the heading column at the bottom left sits a small **`CLEAR`** key,
still two clicks to empty the pattern (`Shift+C`), with the CHOPPER's **`RESET`** beside it in the second spare slot. Its
top row has two BARS-style selectors side by side. On the left, **`GRID`**: two stacked arrow keys and a well showing the
pattern's grid (`1/16`, `1/32` or `1/8T`) and `GRID`; the arrows step and wrap through the three grids, and it is a pattern
edit, not learnable. On the right, **`OCT`**: two stacked arrow keys and a well showing the pattern's signed median octave
(`+0` for silence) and `OCT`; the arrows transpose the whole pattern an octave down or up and are learnable as octave
down/up. The bottom row holds the **`SHUFFLE`** dial under `GRID` and the **`REVERSE`** key under `OCT`, the key the same
width as that selector. `PATTERN`'s `REVERSE` is this device's direction and is learnable as the reverse target.

**`RANDOM`** holds the random controls: its top row carries **`REPEAT RANDOM`** and its **`BARS`** picker, and its bottom
row is right-aligned: **`NOW`** under `REPEAT RANDOM` at the same key height, with the **`DENSITY`** and **scale** dials
(`AMOUNT` on a CHOPPER) in equal cells to its right. **Each device keeps its own `RANDOM` settings**: `DENSITY`, `SCALE`
and the mode are stored with the device, so two machines can roll differently; a new device starts on `50%`, `CHROM`
and `POLY`. On the seven chord-generating faces (`POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY` and `CORGY`) a small mode key
sits at the bottom-left of the heading column under the `RANDOM` title, reading `POLY` (unlit, the default) or `MONO`
(lit); clicking it toggles the mode and marks the session unsaved. There is no mode key on `ACID`, `SAMPLER`, `DRUMS` or
`CHOPPER`. The mode key is MIDI-learnable as the device-scoped `ROLL MODE` toggle, and every control in the `RANDOM` box
is learnable as a device-scoped target under `PATTERN MAPPINGS`: `REPEAT RANDOM` and the mode key (`ROLL MODE` in the
mapping browser) are toggles, `BARS` and `SCALE` are selectors with pickup (a CC sets the position, a Note steps to the
next entry), `DENSITY` is a dial with pickup, and `NOW` is a trigger that rolls the bound device's pattern at once from
that device's own `DENSITY`, `SCALE` and mode — on the selected device the face follows, disarms a pending `CLEAR` and
cancels step entry, while an explicit `DEV n` binding rolls without switching focus; either marks the session unsaved.
The CHOPPER's bottom-right cell is `AMOUNT`, already learnable as its own target, and its `REPEAT RANDOM` face teaches the
shared target while an older saved chopper binding still applies, labelled `CHOPPER REPEAT` in the mapping browser. No
shipped template maps any of them, and a click in a learn session picks the target instead of changing the control.

The sampler and FM machine put their `ADSR`, `LFO1` and `LFO2` boxes in the row beneath their tone dials. Each shared LFO
box is effect-style: its title inside the top-left corner, the shape and destination keys on the left under the heading,
the `RATE`, `DEPTH` and `RETRIG` dials across the middle, and an `ON`/`OFF` switch on the right (`ON` lit at launch; off
gives zero modulation while the phase keeps running, and turning it back on resumes from the same point).

**The transport row below is unchanged for now.** On every face, `DRUMS` included, it still draws its old `REVERSE`,
`TRANS -`, transpose readout, `TRANS +`, `GRID`, grid readout and `LEARN`. So until the drums and transport row follow,
non-drum faces carry the moved controls in both places: `REVERSE` in `PATTERN` and in the transport row; the transpose as
the BARS-style `TR` selector in `DEVICE` and as `TRANS -` / readout / `TRANS +` in the transport row; and the grid as the
`GRID` selector in `PATTERN` and as `GRID` and its readout in the transport row. Both copies drive the same value, so
either one moves the device or the pattern.

## `REPEAT RANDOM` and `BARS`

**`REPEAT RANDOM`** is a live mode, off at launch, in the top row of the `RANDOM` box on every machine except `DRUMS`.
**`BARS`** sits beside it in the same row: a small picker whose value well shows a whole number from `1` to `16` with the
word `BARS` right-aligned inside it; its stacked up/down keys step one bar at a time and wrap between 1 and 16. From the
keyboard, **`Shift+N`** toggles `REPEAT RANDOM` on the focused non-drum device.

Every `BARS`-th bar wrap, `REPEAT RANDOM` rolls the **live** pattern and the bars in between play unchanged:

- On the 303, the sampler, the PolySampler, FM, JUNIOR, TEXZY, RE-PLAYER, CEAZY and CORGY it draws a fresh pattern from that device's
  `DENSITY` and `SCALE`: a step line on the 303, and on the sampler `REPEAT RANDOM` rolls the step line, matching `NOW`.
  On the PolySampler, FM, JUNIOR, TEXZY, RE-PLAYER, CEAZY and CORGY it writes a chord progression in `POLY` or a single-note lead line in
  `MONO`. Every device follows its own saved `DENSITY`, `SCALE` and mode, so one machine can roll chords while another
  rolls a lead line.
- On the CHOPPER it re-chops the slice triggers with **`AMOUNT`**: each step, with probability `AMOUNT`, gets a fresh
  coin-flip gate and a random slice from the slice notes, and otherwise keeps its gate and slice. `AMOUNT` at zero moves
  nothing; at the far right every step re-rolls every `BARS` bars. The chopper's `RESET` sits in `PATTERN`'s heading
  column beside `CLEAR` and restores the whole break in order.

While `REPEAT RANDOM` is on the stored bank pattern is never touched: the roll publishes a new live pattern through the
same channel `NOW` uses, which is what the audio callback plays and what song record and clip automation read. Turning
`REPEAT RANDOM` off stops the roll and commits the evolved pattern into the bank like a hand edit, so it saves; a re-roll
publish registers with the record controller, so `UNDO RECORD` still reaches the pattern before a pass. Arming record on
the song timeline ([`30-song-and-timeline`](30-song-and-timeline.md)) captures the evolution into the timeline.

## `OCT` — the octave selector

The `OCT` selector at the right of `PATTERN`'s top row transposes the whole pattern an octave down or up: its two stacked
arrow keys step it one octave each way. This is not a temporary shift: the notes themselves are rewritten, so the song name
turns amber and a save keeps the new register. While the line runs, the steps you have not reached yet play in the new
octave; a step already triggered keeps the note it played.

Its recessed value well shows the pattern's current octave as a signed number (`+0` for silence); it moves by one each time
the arrows transpose the pattern. Neither arrow stops at the edge of the range. Walk a line far enough up or down and its
notes fall outside what the voice can play: those steps go quiet, because a note the instrument cannot sound is a rest.
Walking back the same number of octaves brings them back.

## `GRID` — the grid selector

The `GRID` selector at the left of `PATTERN`'s top row steps the pattern's grid through `1/16`, `1/32` and `1/8T`, wrapping
at the ends. Its well shows the grid's name and `GRID`, dim at `1/16` and lit otherwise. A grid change is a **pattern
edit**: the pattern changes at once, the step row changes shape with it, and the session is marked unsaved, because the
grid is part of the pattern and travels into the save file and the clipboard with it
([`23-pattern-grids`](23-pattern-grids.md)). The transport row's old `GRID` key still cycles the same grid until the
transport follow-up; `Shift+I` cycles it forward from the keyboard.

## `SHUFFLE`

The swing knob, in the bottom row of `PATTERN` under the `GRID` selector. At zero the steps are even; turned up, the pairs
lean — the first of each pair long, the second short, and the pair still exactly two steps, so the bar is always the same
length. It is the one knob on the row you can sweep and hear immediately, which is why it lives here rather than with the
tone knobs.

## `REVERSE`

The `REVERSE` key in the bottom row of `PATTERN` under the `OCT` selector toggles this device's direction; it is lit while
the device runs backwards, and it is learnable as the reverse target. The transport row's old `REVERSE` does the same
thing until the transport follow-up ([`09-playing`](09-playing.md)).

## `NOW`, with its DENSITY and its SCALE

The bottom row of the `RANDOM` box is right-aligned: **`NOW`** on the left under `REPEAT RANDOM`, at the same key
height, then the **density** dial and the **scale** dial in equal cells to its right. Each device keeps its own
`DENSITY`, `SCALE` and mode: a new device starts on `50%`, `CHROM` and `POLY`, and changing either dial or the mode marks
the session unsaved and is saved with that device. An older song file has no per-device `RANDOM` settings: every device
opens on those defaults (`50%`, `CHROM`, `POLY`), and old session-wide values are not migrated.

- **`NOW`** fills the pattern with a fresh line drawn from this device's two dials and, on the seven chord faces, its
  mode. It is the old `RANDOM` button with a new caption. From the keyboard, **`Shift+R`** rerolls it with the same
  device density, scale and mode and disarms a pending `CLEAR`.
- **The middle dial** prints a percentage: the **density**, half full by default. It decides how full the bar is: on the
  303 and the sampler how many steps sound (0 leaves one guaranteed step, 100% sounds every step); on a CHOPPER how full
  the fresh slice pattern is when `NOW` is pressed; on the seven chord faces it follows the **POLY**/**MONO** rules below.
- **The right dial** prints the **scale** it is on, from `CHROM` to `MAJ PEN`, and snaps to one of six faces like the wave
  switch does: chromatic, major, minor, dorian, minor pentatonic, major pentatonic. On chord faces it chooses the
  progression's harmony in `POLY` and the lead line's pitch set in `MONO`. On a **CHOPPER** this cell holds the `AMOUNT`
  dial instead, because its slices are not scale-based.

What `NOW` keeps is the point: a reroll throws away the gates and the notes and **keeps each step's accent, slide and
velocity**, so the phrasing you put in survives while the tune changes underneath it. It also guarantees at least one step
sounds, even at zero density — a jump start that lands on silence is not a jump start.

On a **PolySampler**, **FM**, **JUNIOR**, **TEXZY**, **RE-PLAYER**, **CEAZY** or **CORGY**, the mode key at the bottom-left of the `RANDOM` box
chooses between two rolls, and `NOW` and `REPEAT RANDOM` both follow it. The key reads `POLY` (unlit, the default) or
`MONO` (lit), and toggling it marks the session unsaved:

- **`POLY`** writes a **chord progression**: triads drawn from the scale dial and voiced smoothly across the bar. The
  **`DENSITY`** curve is **2 chords below 1/3, 4 below 2/3, then 8 up to the grid size at 100%**, so full density writes
  one chord per cell. The step half of the pattern is left untouched, and at least one chord always lands.
- **`MONO`** writes a **single-note lead line**: one-cell notes at most one per cell, each cell sounding with probability
  `DENSITY`, pitched from the scale in **C2–B3 (MIDI 36–59)**. At zero density one note is still guaranteed on the first
  cell, and at 100% every grid cell holds a note. The step half is left untouched, and notes held past a narrower bar are
  left alone.

The mode is per device and saved with it, so one machine can roll chords while another rolls a lead line. The mode key
is learnable as the device-scoped `ROLL MODE` toggle (no shipped template maps it), along with `REPEAT RANDOM`, `BARS`,
`NOW`, `DENSITY` and `SCALE`; a learned `NOW` trigger rolls this device's pattern at once in its own mode, `DENSITY` and
`SCALE`, updating the face and giving way to a pending `CLEAR` and step entry when this device is the selected one, while
an explicit binding to another machine rolls that one without moving the focus. The `OCT` selector transposes the notes
too, and `CLEAR` empties them with
the steps ([`27-the-poly-sampler`](27-the-poly-sampler.md), [`28-the-fm-machine`](28-the-fm-machine.md)).

A CHOPPER's `NOW` writes one-cell slice notes instead, drawn only from the slice rows, as full as this device's `DENSITY`
says ([`36-the-chopper`](36-the-chopper.md)). Every roll is a brand-new line, so there is no undo. Save first if what
you have is worth keeping.

The hover tips for `NOW`, `DENSITY`, `SCALE`, `REPEAT RANDOM` and the mode key are written for the device and the mode:
step line on the 303 and sampler, slice pattern on the CHOPPER, and on the seven chord faces a chord progression in `POLY`
(up to one chord per grid cell at full density) or a single-note lead line in `MONO`; the mode key's tip names the
current mode and what a click switches to.

## The row while the line runs

All of it works with the transport running, and that is how it is meant to be used: octave the second bar, roll a new line
for the break, nudge the shuffle until the steps sit where you want them. Holding `shift` reveals the shortcut letter on
every button that has one — underlined where the caption contains it, appended where it does not, as `NOW R` on `NOW` —
`CLEAR` (`Shift+C`), `NOW` (`Shift+R`), `REPEAT RANDOM` (`Shift+N`), `GRID` (`Shift+I`) and the transport row's keys
([`15-keyboard`](15-keyboard.md)).

## `CLEAR`

`PATTERN`'s only destructive key, in its heading column, and it asks twice: the first click arms it and the key itself says
`CLEAR?`, the second empties the bar's steps — and on a PolySampler its notes with them. **`Shift+C`** is the same
arm-then-clear key from the keyboard: the first press prints `CLEAR?` and the second empties the bar. An arm goes stale
after a couple of seconds, and anything that changes the pattern — a step, an octave move, a `NOW`, a pattern switch —
disarms it, so the second click always means the empty you were just asked about.
[`08-writing-steps`](08-writing-steps.md) covers it beside the step keys, which is where it began.

[`11-the-bank`](11-the-bank.md) is where the patterns live.
