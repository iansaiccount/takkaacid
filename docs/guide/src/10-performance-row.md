# The performance row

The row between the step keys and the bottom action row is what you reach for **while the line is running**. Everything on it is safe
to touch mid-bar, and all of it can be heard without stopping. To build a track that stays in key without knowing any
theory, the seven-step walkthrough at the foot of this page ([Harmonic tracks without music theory](#harmonic-tracks-without-music-theory)) shows the song key, `KEY` and `FORCE NOW` in use.

**Every machine that plays a pattern has this row, in the same place.** The 303, the sampler, the PolySampler, FM, JUNIOR,
TEXZY, RE-PLAYER, CHOPPER, CEAZY and CORGY draw the same three bordered sections — **`DEVICE`** on the left, **`PATTERN`** in the middle
and **`RANDOM`** on the right — aligned with the knob band's three boxes (`ADSR`, `LFO1` and `LFO2`), so a control is
where your hand left it whichever of those faces is on the panel. On every face the three boxes sit in a 112
design px band above the bottom action row; the keyboard and mini piano roll end ten design px above it, and so does the
drum machine's grid ([`22-the-drum-machine`](22-the-drum-machine.md), [`26-the-sampler`](26-the-sampler.md),
[`27-the-poly-sampler`](27-the-poly-sampler.md)). On a roll face the mini piano roll is the taller band: it starts ten
design px below the knob band's effect boxes, so the gaps above and below it are equal; the monophonic step keyboard keeps
its shorter band, and filling that space on those faces belongs to the next phase.

The band is **112 design px** tall and each section is **one LFO box wide and two LFO boxes high (312 × 112 design px)**,
flush with the band. Each title is in its section's top-left corner, the heading column down the left side; the controls
sit in two rows: a top row 42 design px tall inset 7 design px below the box's top edge (the same visual band as an LFO
box's dials), and the 62 px shared row at the bottom. The heading column's spare keys (`COPY`/`PASTE`, the CHOPPER's `RESET`, `KEY`, the mode key, `SWAP RESET` and the drum
`RESET`) sit on the same bottom line as the bottom-row large keys
(`CLEAR`/`REVERSE`, `NOW`/`SWAP` and the `DEVICE` box's face keys), so their bottom borders align; an effects box's
spare keys keep their own four design px inset.

**`DEVICE`** holds the device's own controls. Its top row carries, on the faces that have one, the patch/sample/break
heading button (the card door: the sampler's or PolySampler's patch name, the FM, JUNIOR, TEXZY, CEAZY or CORGY voice name, the RE-PLAYER's
sample name, the CHOPPER's break name) on the left — or, on `DRUMS`, the kit picker showing the current kit's name and
opening the kit browser, which is not learnable like the other heading buttons — and the BARS-style **transpose selector**
at the right on every face: two stacked arrow keys beside a recessed well showing the signed semitone count (`+0`, `-2`, …)
and `TR`. The arrows step this device's transpose one semitone up or down; they are learnable as the transpose up/down
targets; the transpose moves **the device on the panel**, and a second machine keeps its own. On `ACID` there is no
heading, so only the selector sits there. The bottom row carries the face's own keys in
equal cells:
**`STRETCH`** and **`QUALITY`** on `SAMPLER`, `POLYSAMPLER` and `CHOPPER`; **`REPITCH`**, **`RESTART`**, **`STRETCH`** and
**`QUALITY`** (its `QUALITY` key fourth) on `RE-PLAYER`; nothing on `FM`, `JUNIOR`, `TEXZY`, `CEAZY`, `CORGY`, `ACID` and
`DRUMS`. On the pitched sample players the stretch key
starts dark with tape-style playback; lit, the keyboard sets pitch while the session tempo sets duration relative to the
default `130` BPM, so a 1/16th sample stays a 1/16th at every tempo. The key reads `TAPE` while it is off at launch and
`STRETCH` while it is lit. The `QUALITY` key beside it starts on `LIVE` (lit), the lighter default engine in use; `HI-Q`
(dark) is the spectral engine whose main benefit is strings and pads and which can have a performance hit (more CPU per
sounding voice, and ~0.6 MB of spectral workspace reserved per voice even while `LIVE` plays); with `STRETCH` off both play
tape, and `QUALITY` is sampled at note-on, not learnable and saved
([`26-the-sampler`](26-the-sampler.md), [`35-the-re-player`](35-the-re-player.md)). The CHOPPER's mode key reads `SPEED`
while off (the launch state) and `STRETCH` while lit, and the CHOPPER also puts its `QUALITY` key immediately right of that mode key (`HI-Q` dark at launch, `LIVE` lit); these `QUALITY` keys are face-only and not learnable, and `DRUMS` has none.

**`PATTERN`** holds the pattern's own controls. In the heading column sit the small spare keys: **`COPY`** and **`PASTE`**
([`21-copy-and-paste`](21-copy-and-paste.md)), with the CHOPPER's **`RESET`** in the third spare slot. `COPY` writes the
pattern to the clipboard and wears an inner collar while the clipboard still holds the pattern on screen; `PASTE` is
greyed out and unclickable until the clipboard holds a pattern, and pastes when it does. Its top row has two BARS-style
selectors side by side on the non-drum faces. On the left, **`GRID`**: two stacked arrow keys and a well showing the
pattern's grid (`1/16`, `1/32` or `1/8T`) and `GRID`; the arrows step and wrap through the three grids, and it is a pattern
edit, not learnable. On the right, **`OCT`**: two stacked arrow keys and a well showing the pattern's signed median octave
(`+0` for silence) and `OCT`; the arrows transpose the whole pattern an octave down or up and are learnable as octave
down/up. On `DRUMS` the `GRID` selector spans the whole top row and there is no `OCT` selector. The bottom row holds the
**`SHUFFLE`** dial strip at the left, its face sharing the `GRID` selector's left edge, then the **`CLEAR`** key and the
**`REVERSE`** key in equal cells to its right, each 42 design px tall. The `CLEAR` key still takes two clicks, `Shift+C`,
to empty the pattern; **`REVERSE`** is this device's direction and is learnable as the reverse target; `SHUFFLE` is the
device's swing. All three work on a drum machine's hit masks as well as on a 303's steps.

**`RANDOM`** holds the random controls: its top row carries **`REPEAT RANDOM`** and its **`BARS`** picker, and its bottom
row is right-aligned with `NOW`, `DENSITY` and `SCALE` (or `AMOUNT` on a CHOPPER) in equal cells: **`NOW`** under `REPEAT
RANDOM` at the same key height, then **`DENSITY`**, then the **`SCALE`** arrow picker — a 42-high arrow selector whose two
stacked arrows wrap through all sixteen scales and whose well shows the scale's short name beside the dim caption
`SCALE`. On every face with a scale — `ACID`, `SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `CEAZY`, `CORGY` and
`RE-PLAYER` — a small **`KEY`** toggle sits at the bottom-left of the heading column under the `RANDOM` title. It is dim
and face-inert while the song key is `OFF`; and while `KEY` is on with a song key set, the `SCALE` picker is replaced by
**`FORCE NOW`** and the device follows the song key ([`04-the-face`](04-the-face.md) has the top band's key picker and
[the section below](#harmonic-tracks-without-music-theory) the plain-language walkthrough). **Each device keeps its own
`RANDOM` settings**: `DENSITY`, `SCALE`, the mode and `KEY` are stored with the device, so two machines can roll
differently; a new device starts on `50%`, `CHROM`, `POLY` and `KEY` off. On the seven chord-generating faces
(`POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY` and `CORGY`) a small mode key sits in the heading column
immediately right of `KEY`, reading `POLY` (unlit, the default) or `MONO` (lit); clicking it toggles the mode and marks the
session unsaved. There is no mode key on `ACID`, `SAMPLER`, `DRUMS` or `CHOPPER`. On `DRUMS` the bottom-right cell is
**`SWAP`** and a small **`RESET`** key sits at the bottom-left of the heading column; there is no `SCALE` picker, no `KEY`
toggle, no `FORCE NOW` and no mode key, and `DENSITY` is dimmed and face-inert while `SWAP` is lit. A `CHOPPER` has no
`KEY` toggle or `FORCE NOW` either: its bottom-right cell is `AMOUNT` and its slices are not pitched, so the song key leaves
it alone. The mode key is MIDI-learnable as the device-scoped `ROLL MODE` toggle, and every control in the `RANDOM` box
is learnable as a device-scoped target under `PATTERN MAPPINGS`: `REPEAT RANDOM`, the mode key (`ROLL MODE` in the
mapping browser), `SWAP` and `KEY` are toggles, `SWAP RESET` and `FORCE NOW` are triggers, `BARS` and `SCALE` are selectors
with pickup (a CC sets the position, a Note steps to the next entry), `DENSITY` is a dial with pickup, and `NOW` is a
trigger that rolls the bound device's pattern at once from that device's own `DENSITY`, `SCALE` and mode (or the song key
while `KEY` is on) — on the selected device the face follows, disarms a pending `CLEAR` and cancels step entry, while an
explicit `DEV n` binding rolls without switching focus; either marks the session unsaved.
On non-drum devices `SWAP` and `SWAP RESET` are inert (the face does not draw them).
The CHOPPER's bottom-right cell is `AMOUNT`, already learnable as its own target, and its `REPEAT RANDOM` face teaches the
shared target while an older saved chopper binding still applies, labelled `CHOPPER REPEAT` in the mapping browser. No
shipped template maps any of them, and a click in a learn session picks the target instead of changing the control.

The sampler and FM machine put their `ADSR`, `LFO1` and `LFO2` boxes in the row beneath their tone dials. Each shared LFO
box is effect-style: its title inside the top-left corner, the shape and destination keys on the left under the heading,
the `RATE`, `DEPTH` and `RETRIG` dials across the middle, and an `ON`/`OFF` switch on the right (`ON` lit at launch; off
gives zero modulation while the phase keeps running, and turning it back on resumes from the same point).

The bottom action row below the boxes carries `BANKS`, `SAVE`, `MIX`, `ROLL`, `STEP`, `LEARN` and `TIMELINE` on every face; while the timeline view is open that last key reads `DEVICE`; `ROLL` is greyed out and inert on `ACID`, `SAMPLER` and `DRUMS`, and the other six always work
([`04-the-face`](04-the-face.md), [`39-the-three-views`](39-the-three-views.md)). `MIX` swaps the knobs, the performance row and the step keys for the mixing console
([`24-the-mixer`](24-the-mixer.md)); `STEP` is the writing mode described on [`08-writing-steps`](08-writing-steps.md) and, on a
drum machine, with [`22-the-drum-machine`](22-the-drum-machine.md).

## `REPEAT RANDOM` and `BARS`

**`REPEAT RANDOM`** is a live mode, off at launch, in the top row of the `RANDOM` box on every machine including `DRUMS`.
**`BARS`** sits beside it in the same row: a small picker whose value well shows a whole number from `1` to `16` with the
word `BARS` right-aligned inside it; its stacked up/down keys step one bar at a time and wrap between 1 and 16. From the
keyboard, **`Shift+N`** toggles `REPEAT RANDOM` on the focused device.

Every `BARS`-th bar wrap, `REPEAT RANDOM` rolls the **live** pattern and the bars in between play unchanged:

- On the 303, the sampler, the PolySampler, FM, JUNIOR, TEXZY, RE-PLAYER, CEAZY and CORGY it draws a fresh pattern from that device's
  `DENSITY` and `SCALE`, or from the song key while that device's `KEY` is on: a step line on the 303, and on the sampler `REPEAT RANDOM` rolls the step line, matching `NOW`. On the PolySampler, FM, JUNIOR, TEXZY, RE-PLAYER, CEAZY and CORGY it
  writes a chord progression in `POLY` or a single-note lead line in `MONO`. Every device follows its own saved `DENSITY`,
  `SCALE`, mode and `KEY`, so one machine can roll chords while another rolls a lead line. `DRUMS` and `CHOPPER` are not
  pitched and ignore the song key.
- On the CHOPPER it re-chops the slice triggers with **`AMOUNT`**: each step, with probability `AMOUNT`, gets a fresh
  coin-flip gate and a random slice from the slice notes, and otherwise keeps its gate and slice. `AMOUNT` at zero moves
  nothing; at the far right every step re-rolls every `BARS` bars. The chopper's `RESET` sits in `PATTERN`'s heading
  column beside `CLEAR` and restores the whole break in order.
- On `DRUMS` with `SWAP` off, every `BARS`-th bar wrap rolls fresh hit masks at this device's `DENSITY`: each of the
  sixteen voices on each step of the bar strikes at that probability, a surviving hit keeps its accent, and at least one
  plain `KICK` on step 0 is guaranteed when none lands. With `SWAP` on it reshuffles the device's voice mapping instead
  and leaves the pattern untouched.

While `REPEAT RANDOM` is on the stored bank pattern is never touched: the roll publishes a new live pattern through the
same channel `NOW` uses, which is what the audio callback plays and what song record and clip automation read. Turning
`REPEAT RANDOM` off stops the roll and commits the evolved pattern into the bank like a hand edit, so it saves (a
`SWAP`-on drum reshuffle changes only runtime performance state and commits nothing); a re-roll
publish registers with the record controller, so `UNDO RECORD` still reaches the pattern before a pass. Arming record on
the timeline view ([`30-song-and-timeline`](30-song-and-timeline.md)) captures the evolution into the timeline.

## `OCT` — the octave selector

The `OCT` selector at the right of `PATTERN`'s top row on the non-drum faces transposes the whole pattern an octave down
or up: its two stacked arrow keys step it one octave each way. `DRUMS` has no `OCT` selector; the `GRID` selector spans
its whole top row. This is not a temporary shift: the notes themselves are rewritten, so the song name
turns amber and a save keeps the new register. While the line runs, the steps you have not reached yet play in the new
octave; a step already triggered keeps the note it played.

Its recessed value well shows the pattern's current octave as a signed number (`+0` for silence); the value is in the dim
silk at `+0` or on silence and in the accent ink once the pattern is moved. It moves by one each time
the arrows transpose the pattern. Neither arrow stops at the edge of the range. Walk a line far enough up or down and its
notes fall outside what the voice can play: those steps go quiet, because a note the instrument cannot sound is a rest.
Walking back the same number of octaves brings them back.

## `GRID` — the grid selector

The `GRID` selector at the left of `PATTERN`'s top row steps the pattern's grid through `1/16`, `1/32` and `1/8T`, wrapping
at the ends. On `DRUMS` it spans the whole top row. Its well shows the grid's name and `GRID`; `1/16` is in the dim silk
and `1/32`/`1/8T` are in the accent ink. A grid change is a **pattern
edit**: the pattern changes at once, the step row changes shape with it, and the session is marked unsaved, because the
grid is part of the pattern and travels into the save file and the clipboard with it
([`23-pattern-grids`](23-pattern-grids.md)). `Shift+I` cycles it forward from the keyboard.

## `SHUFFLE`

The swing knob, at the left of the bottom row of `PATTERN`, its dial face sharing the `GRID` selector's left edge. At zero
the steps are even; turned up, the pairs
lean — the first of each pair long, the second short, and the pair still exactly two steps, so the bar is always the same
length. It is the one knob on the row you can sweep and hear immediately, which is why it lives here rather than with the
tone knobs. On `DRUMS` it sits here too, not in the dial row.

## `REVERSE`

The `REVERSE` key in the bottom row of `PATTERN` beside `CLEAR` toggles this device's direction; it is lit while
the device runs backwards, and it is learnable as the reverse target ([`09-playing`](09-playing.md)).

## `NOW`, with its DENSITY and its SCALE

The bottom row of the `RANDOM` box is right-aligned: **`NOW`** on the left under `REPEAT RANDOM`, at the same key
height, then the **density** dial and the **scale** arrow picker in equal cells to its right. Each device keeps its own
`DENSITY`, `SCALE`, mode and `KEY`: a new device starts on `50%`, `CHROM`, `POLY` and `KEY` off, and changing any of them
marks the session unsaved and is saved with that device. When `KEY` is on and a song key is set, the scale cell holds
`FORCE NOW` instead of the scale picker and `NOW`, `REPEAT RANDOM` and played notes follow the song key (see the next
section and [the plain-language walkthrough](#harmonic-tracks-without-music-theory)). An older song file has no per-device
`RANDOM` settings: every device opens on those defaults (`50%`, `CHROM`, `POLY`) with `KEY` off and the song key `OFF`, and
old session-wide values are not migrated.

- **`NOW`** fills the pattern with a fresh line drawn from this device's density, scale and, on the seven chord faces, its
  mode — or from the song key while this device's `KEY` is on. It is the old `RANDOM` button with a new caption. From the
  keyboard, **`Shift+R`** rerolls it with the same device density, scale and mode (or the song key) and disarms a pending
  `CLEAR`.
- **The middle dial** prints a percentage: the **density**, half full by default. It decides how full the bar is: on the
  303 and the sampler how many steps sound (0 leaves one guaranteed step, 100% sounds every step); on a CHOPPER how full
  the fresh slice pattern is when `NOW` is pressed; on `DRUMS` how many of the sixteen voices strike on each step; on the
  seven chord faces it follows the **POLY**/**MONO** rules below. On `DRUMS` the dial is dimmed and ignores the pointer
  while `SWAP` is lit: its stored value is kept and learned or controller writes still update it.
- **The right cell** is the **`SCALE`** arrow picker: two stacked arrows wrap through the sixteen scales and the well
  shows the scale's short name beside `SCALE` — `CHROM`, `MAJOR`, `MINOR`, `DORIAN`, `MIN PEN`, `MAJ PEN`, `PHRYG`,
  `LYDIAN`, `MIXO`, `LOCRIAN`, `HARMIN`, `MELMIN`, `PHR DOM`, `BLUES`, `WHOLE` and `DIMIN` — rooted on C and saved with the
  device (the first six keep their saved positions, so an older song opens on the same scale). The scales are chromatic,
  major, minor, dorian, minor pentatonic, major pentatonic, phrygian, lydian, mixolydian, locrian, harmonic minor,
  melodic minor, phrygian dominant, blues, whole tone and half-whole diminished; chord triads draw from the scale's own
  notes, except that chromatic borrows major so its chords are tonal rather than clusters of semitones. On chord faces it
  chooses the progression's harmony in `POLY` and the lead line's pitch set in `MONO`. While this device's `KEY` is on and
  a song key is set, the scale picker is not drawn: its cell is the **`FORCE NOW`** key and the song key's Major or Minor
  scale replaces this picker for `NOW`, `REPEAT RANDOM` and played notes. On a **CHOPPER** this cell holds the `AMOUNT`
  dial instead, because its slices are not scale-based; on `DRUMS` it holds `SWAP`.

What `NOW` keeps is the point: a reroll throws away the gates and the notes and **keeps each step's accent, slide and
velocity**, so the phrasing you put in survives while the tune changes underneath it. It also guarantees at least one step
sounds, even at zero density — a jump start that lands on silence is not a jump start.

On a **PolySampler**, **FM**, **JUNIOR**, **TEXZY**, **RE-PLAYER**, **CEAZY** or **CORGY**, the mode key in the heading column immediately right of `KEY`
chooses between two rolls, and `NOW` and `REPEAT RANDOM` both follow it. The key reads `POLY` (unlit, the default) or
`MONO` (lit), and toggling it marks the session unsaved:

- **`POLY`** writes a **chord progression**: triads drawn from the scale and voiced smoothly across the bar. The
  **`DENSITY`** curve is **2 chords below 1/3, 4 below 2/3, then 8 up to the grid size at 100%**, so full density writes
  one chord per cell. The step half of the pattern is left untouched, and at least one chord always lands.
- **`MONO`** writes a **single-note lead line**: one-cell notes at most one per cell, each cell sounding with probability
  `DENSITY`, pitched from the scale in **C2–B3 (MIDI 36–59)**. At zero density one note is still guaranteed on the first
  cell, and at 100% every grid cell holds a note. The step half is left untouched, and notes held past a narrower bar are
  left alone.

The mode is per device and saved with it, so one machine can roll chords while another rolls a lead line. The mode key
is learnable as the device-scoped `ROLL MODE` toggle (no shipped template maps it), along with `REPEAT RANDOM`, `BARS`,
`NOW`, `DENSITY`, `SCALE`, the `KEY` toggle and the `FORCE NOW` trigger; a learned `NOW` trigger rolls this device's
pattern at once in its own mode, `DENSITY` and `SCALE` (or the song key while `KEY` is on), updating the face and giving
way to a pending `CLEAR` and step entry when this device is the selected one, while
an explicit binding to another machine rolls that one without moving the focus. The `OCT` selector transposes the notes
too, and `CLEAR` empties them with
the steps ([`27-the-poly-sampler`](27-the-poly-sampler.md), [`28-the-fm-machine`](28-the-fm-machine.md)).

A CHOPPER's `NOW` writes one-cell slice notes instead, drawn only from the slice rows, as full as this device's `DENSITY`
says ([`36-the-chopper`](36-the-chopper.md)). Every roll is a brand-new line, so there is no undo. Save first if what
you have is worth keeping.

On a **drum machine** the `RANDOM` box is shaped differently: its bottom-right cell holds **`SWAP`**, a small **`RESET`**
key sits at the bottom-left of the heading column under the `RANDOM` title, and `DENSITY` is dimmed and face-inert while
`SWAP` is lit. With `SWAP` off, `NOW` rolls fresh hit masks at this device's `DENSITY` (each voice on each step of the bar
strikes at that probability, a surviving hit keeps its accent, new hits are plain, at least one plain `KICK` on step 0 is
guaranteed when none lands, and the 303 note fields and out-of-bar steps are left alone). With `SWAP` lit, `NOW` reshuffles
the device's voice mapping to a fresh random permutation of the sixteen trigger rows and leaves the pattern untouched, and
marks nothing unsaved. `RESET` puts every row back on its own voice, leaves `SWAP` as set and does not dirty. The mapping
is runtime performance state: it is not saved, and a song or device load resets it to identity. While a mapping is set,
each grid row's label names the voice it now plays, each row's group button resolves that mapped voice, the selected row's
dials, filter and mute resolve that mapped voice, and sequenced steps, `HIT` and live MIDI all play the mapped voice. `SWAP` and `RESET` are learnable as the `SWAP` and
`SWAP RESET` targets, and no shipped template maps them.

The hover tips for `NOW`, `DENSITY`, `SCALE`, `REPEAT RANDOM`, `KEY`, `FORCE NOW` and the mode key are written for the device and the mode:
step line on the 303 and sampler, slice pattern on the CHOPPER, hit masks or a voice reshuffle on the drums, and on the
seven chord faces a chord progression in `POLY`
(up to one chord per grid cell at full density) or a single-note lead line in `MONO`; the `NOW` and `SCALE` tips mention
the song key while `KEY` is on, the `KEY` tip says whether a key is set and whether following is on, and the mode key's
tip names the current mode and what a click switches to.

## The song key, `KEY` and `FORCE NOW`

The song's key is chosen in the top band's **`KEY`** picker, left of the tempo and right of the tape deck
([`04-the-face`](04-the-face.md)). Its well reads `OFF` or one of the **24 Major/Minor keys** (`C MAJ`, `C MIN`,
`C# MAJ`, …, `B MIN`); the arrows clamp at `OFF` and `B MIN` rather than wrapping, and the picker is face-only, not
learnable. The key belongs to the song, is shared by every device, is saved with it and is not changed by a rack load. A
song written before the key existed opens with it `OFF`.

On every face with a scale — `ACID`, `SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `CEAZY`, `CORGY` and `RE-PLAYER`
— the `RANDOM` box's small **`KEY`** toggle sits at the bottom-left of the heading column. It is per device and saved with
it, and it starts off on a new device. While the song key is `OFF` the `KEY` key is **dimmed and face-inert** (a normal
click changes nothing, and its tip explains that a key must be chosen first; a click while `LEARN` is choosing still picks
its target); if `KEY` was on when the song key went
`OFF`, its state is kept and it resumes following the next key you choose. Turning `KEY` on or off marks the session
unsaved.

While `KEY` is on **and** a song key is set, this device follows the song key:

- **`NOW` and `REPEAT RANDOM`** draw from the song key's root and its Major or Minor scale instead of the device's own
  `SCALE`. On the seven chord faces `POLY` chords are diatonic to the key and `MONO` lead lines use its notes; on the 303
  and sampler the step line uses them too. The device's own `SCALE` value is kept for when `KEY` goes off.
- **Played notes snap to the key**: notes from MIDI, the computer keyboard, `STEP`/roll entry and previews are moved to the
  nearest in-key note (ties snap to the lower note). A held note still releases by the raw key it came from, so changing the
  key or turning `KEY` off mid-note cannot strand it. `DRUMS` hits and `CHOPPER` slices are not pitched and are never
  snapped.
- **The scale picker is replaced by `FORCE NOW`** in the same bottom-right cell of the `RANDOM` box. Turning `KEY` on
  alone does not change the pattern in front of you; **`FORCE NOW`** snaps every pitch in the pattern into the song key
  now, keeping each step's and note's timing, lengths, accents, slides, velocities and rests. A rest's stored pitch snaps
  too, so in a key whose notes differ from C even an all-rest bar can move; it marks the session unsaved only when a pitch
  in the pattern moved, and disarms a pending `CLEAR` like `NOW` does. It is learnable as the device-scoped `FORCE NOW`
  trigger.
- **The piano roll marks in-key rows** on every roll face while a song key is set, whether or not that device's `KEY` is
  on: each row whose pitch class is in the key wears the accent ink on its gutter label and a small accent marker at the
  left edge of the gutter. The black-and-white row shading stays as it was, and a `CHOPPER`'s slice rows are never marked.

With `KEY` off, or the song key `OFF`, nothing changes: the `SCALE` picker returns, rolls use the device's scale, played
notes stay unsnapped and the roll is unmarked. `KEY` is learnable as the device-scoped `KEY` toggle and `FORCE NOW` as the
device-scoped `FORCE NOW` trigger; the song-key picker itself has no learn target, and no shipped template maps any of
them. `DRUMS` and `CHOPPER` have neither `KEY` nor `FORCE NOW` on their faces and are unaffected by the song key.

## Harmonic tracks without music theory

![A PolySampler following the song key C MAJ: the top-band KEY well reads C MAJ, the RANDOM box's KEY toggle is lit, FORCE NOW stands in the SCALE cell, and the mini preview holds a chord progression in the key](img/song-key.png)

You do not need to know scales or chord names to build a track that stays in key. The synth does the theory for you; you
pick a mood and press a few keys.

1. **Pick a key in the top band.** The `KEY` picker sits left of the BPM. Its up arrow steps from `OFF` to `C MAJ`, then
   `C MIN`, `C# MAJ`, and so on through all 24 keys. **`C MAJ` is bright** and happy; **`A MIN` is dark** and moody. Pick
   one — `C MAJ` or `A MIN` is a good start — and every machine in the rack now knows the song's key.
2. **Turn `KEY` on for the machine you want to write for.** In the `RANDOM` box at the bottom right, click the small
   `KEY` toggle at the bottom-left of its heading column. It lights. The `SCALE` picker beside `NOW` and `DENSITY`
   disappears and is replaced by **`FORCE NOW`**. Each device has its own `KEY` toggle: you can have a chord machine follow
   the key while another machine keeps its own scale.
3. **Press `NOW` — or turn on `REPEAT RANDOM`.** On a PolySampler, FM, JUNIOR, TEXZY, RE-PLAYER, CEAZY or CORGY, `NOW`
   writes a chord progression in the key (`POLY`), or a single-note melody (`MONO`) if you click the `POLY`/`MONO` key. On
   the 303 and sampler it writes a step line in the key. With `REPEAT RANDOM` on, every `BARS` bars it writes a fresh one
   that still fits the key, so the harmony stays together while the notes change.
4. **Already have a pattern? Snap it with `FORCE NOW`.** Clicking `FORCE NOW` moves every note in the current pattern to
   the nearest note of the song key. The rhythm, note lengths, accents, slides, velocities and rests stay exactly as they
   were; only the pitches move into the key, and an in-bar rest's stored pitch snaps too, so in a key other than C even an
   all-rest bar can move. The session is marked unsaved only if a pitch in the pattern moved.
   Nothing happens until you click it, so trying another key is safe.
5. **Play along and it stays in key.** Notes from a MIDI controller or the computer keyboard snap to the nearest in-key
   note while `KEY` is on, so a wrong note lands in the key instead.
6. **See the key in the piano roll.** On any roll face with a key set, the rows that belong to the key are marked in the
   accent colour down the left edge and on their note names, so the safe notes are the ones marked. Click a marked row to
   hear it.
7. **Change your mind.** Step the top-band `KEY` picker to another key and the roll's marks, `NOW`, `REPEAT RANDOM` and the
   snap all follow it. Turn a device's `KEY` off and its `SCALE` picker comes back and everything behaves as it did before;
   step the picker to `OFF` to turn key follow off for the whole song.

`DRUMS` and `CHOPPER` are **unaffected**: their hits and slices are not pitched notes, they have no `KEY` toggle or
`FORCE NOW`, and the song key leaves their patterns and rolls alone. Use them as they are, and give the pitched machines the
song key.

## The row while the line runs

All of it works with the transport running, and that is how it is meant to be used: octave the second bar, roll a new line
for the break, nudge the shuffle until the steps sit where you want them. Holding `shift` reveals the shortcut letter on
every button that has one — underlined where the caption contains it, appended where it does not, as `NOW R` on `NOW` —
`CLEAR` (`Shift+C`), `NOW` (`Shift+R`), `REPEAT RANDOM` (`Shift+N`), `GRID` (`Shift+I`) and the bottom action row's own
keys ([`15-keyboard`](15-keyboard.md)).

## `CLEAR`

`PATTERN`'s only destructive key, in its bottom row beside `REVERSE`, and it asks twice: the first click arms it and the
key itself says `CLEAR?`, the second empties the bar's steps — on a PolySampler its notes with them, on a drum machine its
hit masks. **`Shift+C`** is the same
arm-then-clear key from the keyboard: the first press prints `CLEAR?` and the second empties the bar. An arm goes stale
after a couple of seconds, and anything that changes the pattern — a step, an octave move, a `NOW`, a pattern switch —
disarms it, so the second click always means the empty you were just asked about.
[`08-writing-steps`](08-writing-steps.md) covers it beside the step keys, which is where it began.

[`11-the-bank`](11-the-bank.md) is where the patterns live.
