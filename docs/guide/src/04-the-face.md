# The face

![The panel, a first run](img/first-sound.png)

Six bands, top to bottom: the strip, the top strip, the knob row, the step row, the performance row and the bottom action row. Read them in the order your eye meets them and the whole machine is named.

## The strip

![The strip: two rows of four slots, filled cells and empty slots, and the add key](img/strip.png)

The band the panel gained, and the only one that is about the rack rather than about the device on it. It is **62 design px**
high — two rows of four 30 px slots with a 2 px gap — and every slot is always drawn: the devices in the rack fill the slots
first, row by row (the first four across the top row, the next four across the bottom), and the rest are recessed `EMPTY SLOT`
cells that open the add-device picker on a click. A filled cell carries its name, a round **MIDI activity lamp**, its `S` solo, its `M` mute,
its `KEY LOCK` and `AUTO LOCK` icon keys, and the selected cell's border and caret; `+` at the right wall, full height,
adds another. The lamp is a status indicator, not a button: it lights for about 150 ms whenever that device receives
external MIDI — notes delivered to it, or a mapped controller or button note addressed to it — and stays dark otherwise;
transport playing, MIDI clock and transport bytes, internal edits and computer-keyboard or automation activity do not
light it. Mapped controller or button-note activity follows the `AUTO LOCK` chain: with the chain empty a mapped
controller or button note lights every device it targets, and with a chain set it lights only the automation-locked
devices, like `KEY LOCK` gates note delivery — an explicit `DEV n` mapping still drives its own device, while the lamp
follows the lock gate. [`18-a-rack-of-devices`](18-a-rack-of-devices.md) is that page.

## The top strip

![The top strip](img/top-strip.png)

- **The volume knob**, in the left corner, standing alone — the level out of the machine, not part of the sound.
- **The wordmark** `takka-acid`.
- **the song name**, in the band's left cluster: amber while you have unsaved changes, plain silk once the session is on
  disk. [`03-first-sound`](03-first-sound.md) explains the two states.
- **The gear** and the **`?`** — the two round keys that open the settings card and the help card.
- **The tape deck**, seven keys drawn as shapes rather than letters and grouped close together: `BACK`, `PLAY`, `PAUSE`,
  `STOP`, `FWD` and `REC`, then **`PANIC`** with a warning triangle and exclamation mark. `PLAY` and `PAUSE` light from the
  transport, `REC` lights when armed or recording, `BACK` and `FWD` step the song playhead one bar back or forward, and
  `PANIC` cuts every machine and effect tail to silence at once and stops the transport. [`09-playing`](09-playing.md) is
  the page for them.
- **The song key picker**, right of the tape deck and left of the tempo: two stacked arrow keys at the left of a recessed
  well whose dim caption is `KEY`. The well reads `OFF` at launch or a root and mode such as `C MAJ` or `A MIN`, and its
  arrows step through `OFF` and the **24 Major/Minor keys** — root-chromatic, Major then Minor (`C MAJ`, `C MIN`,
  `C# MAJ`, `C# MIN`, …, `B MAJ`, `B MIN`) — clamping at both ends rather than wrapping. It is the song's key, shared by
  every device and saved with the song; a key set in the well is in the accent ink and `OFF` in the dim silk. It is
  face-only and not learnable: a click while `LEARN` is choosing does nothing. Hovering it reads `SONG KEY`. The `RANDOM`
  box's `KEY` toggle lets a device follow it ([`10-performance-row`](10-performance-row.md#harmonic-tracks-without-music-theory)).
- **The tempo stepper** beside the pattern readout, right of the song key picker: two stacked arrow keys (up and down,
  like the other arrow selectors) at the number's left, one BPM a press, with the number in its own recessed well and no plate border around the stepper.
- **Two readouts** at the right: the pattern that is playing (`A1` … `H8`) beside a dim `PTN` caption, and the tempo
  in BPM beside a dim `BPM` caption. Both are recessed wells painted in the normal face font — the value at the left,
  its caption at the right — and both answer the pointer: hover one and it says what it is.
  The value is in the accent ink; the caption is the dim silk. While a `TEMPO` automation lane drives a playing song, the
  tempo well shows the driven lane BPM and wears a rectangular accent outline ([`30-song-and-timeline`](30-song-and-timeline.md)).

From left to right the top strip runs volume knob, wordmark, the song name with its gear and help cluster, the tape deck,
the `KEY` picker, the tempo stepper, then the pattern and tempo readouts.

The top band has no rule above or below it, and its controls sit clear of the corner screws.

## The knob row

![The knob row](img/knob-row.png)

Seven knobs, in the order the panel draws them: **SAW** (the wave), **TUNING**, **CUT OFF**, **RESONANCE**, **ENV MOD**,
**DECAY**, **ACCENT**. They share one face height and caption baseline with the seventh cell on the other machines — the
sampler's `ZONE`, the FM and TEXZY `ALGO`, the JUNIOR `WAVE`, the RE-PLAYER `START`, the CHOPPER `SPEED`, the CEAZY pickers and
the CORGY `MODE` — so the row reads as one strip with no dial crowding its neighbour. [`06-the-knobs`](06-the-knobs.md) takes
them one at a time.

## The step row

![The step row](img/step-row.png)

One key per step of the bar — sixteen at `1/16`, twelve at `1/8T`, thirty-two at `1/32` ([`23-pattern-grids`](23-pattern-grids.md)) —
each printing its note (`A1`, `C2`, `E1`, or `--` for a rest), and a row of small LEDs above: one
lit while that step is playing or holds a note, and ringed when the step is accented. The step you have selected wears an
amber outline around the whole key.

In the corner of each keycap, its number, 1 to the bar's last step. An amber bar under a keycap means slide; the `>` beside the note says it will
really glide into the next step. A slide whose next step is a rest keeps the bar but drops the arrow, because there is
nothing for it to glide into.

The step row sits in the band above the three performance boxes and ends ten design px above them. A roll face puts a mini
preview of its notes in a taller band: it starts ten design px below the knob row's effect boxes and ends ten design px
above the three performance boxes, so the gaps above and below it are equal. The monophonic step keyboard keeps its shorter
band, and filling that space there belongs to the next phase. Opening the roll expands the editor over the knob and step bands and leaves the three performance boxes visible and
interactive below it.

## The performance row

The things you reach for while the line is running sit in three bordered sections — **`DEVICE`** on the left, **`PATTERN`** in
the middle and **`RANDOM`** on the right — each **one LFO box wide (312 design px) and two LFO boxes high (112)** and aligned
with the three boxes of the knob band above: `DEVICE` under `ADSR`, `PATTERN` under `LFO1`, `RANDOM` under `LFO2`. The
three sections sit in a **112 design px** band above the bottom action row on every face; the step row, or the mini piano
roll, ends ten design px above them. Each section's title is in its top-left corner. [`10-performance-row`](10-performance-row.md) is that page.

**`DEVICE`** holds the device's own controls. Its top row carries the patch/sample/break heading button on the faces that
have one — the sampler's or PolySampler's patch name (`SAMPLER INIT`), the FM, JUNIOR, TEXZY, CEAZY or CORGY voice name (`CORGY INIT`), the
RE-PLAYER's sample name (`NO SAMPLE`), the CHOPPER's break name (`NO BREAK`) or, on `DRUMS`, the kit picker showing the
current kit name — and a BARS-style **transpose selector** at the right on every face: two stacked arrow keys beside a
recessed well showing the signed semitone count (`+0`, `-2`, …) and `TR`. Its arrows step this device's transpose a
semitone up or down and are learnable as the transpose up/down targets. On `ACID` there is no heading, so only the selector
sits there. The shared patch and break card that a heading opens carries a `search` filter field above its voice list
and bank menu, with `PREV`/`NEXT` and `PAGE n / m` paging; the `SAMPLER` and `POLYSAMPLER` `PATCH` card is that same card, with
its banks, the audition headphone, the pencil on every row and the `NEW PATCH FROM A SAMPLE` import key
([`05-the-three-cards`](05-the-three-cards.md)). The bottom row carries the face's own keys in equal cells: `STRETCH` and `QUALITY` on `SAMPLER`, `POLYSAMPLER` and `CHOPPER`; `REPITCH`, `RESTART`, `STRETCH` and
`QUALITY` on `RE-PLAYER`; nothing on `FM`, `JUNIOR`, `TEXZY`, `CEAZY`, `CORGY`, `ACID` and `DRUMS`. On the pitched sample players the stretch key starts
dark, reading `TAPE` while off and `STRETCH` while lit; on the `CHOPPER` the mode key reads `SPEED` while off and `STRETCH`
while lit. The `QUALITY` key is face-only and not learnable. On `DRUMS` the kit picker opens the kit browser and is not
learnable, like the other heading buttons.

**`PATTERN`** holds the pattern's own controls. In the heading column sit the small spare keys: **`COPY`** and **`PASTE`**
([`21-copy-and-paste`](21-copy-and-paste.md)), with the CHOPPER's `RESET` in the third spare slot. Its top row has two
BARS-style selectors on the non-drum faces: **`GRID`** on the left, whose arrows step the pattern through `1/16`, `1/32`
and `1/8T` (the well shows the grid and `GRID`; not learnable), and **`OCT`** on the right, whose arrows move the whole
line an octave down or up (the well shows the pattern's signed median octave and `OCT`; learnable as octave down/up). On
`DRUMS` the `GRID` selector spans the whole top row and there is no `OCT` selector. The bottom row holds the **`SHUFFLE`**
dial strip at the left, its face sharing the `GRID` selector's left edge, then the **`CLEAR`** key and the **`REVERSE`**
key in equal cells to its right. The `CLEAR` key takes two clicks, `Shift+C`, to empty the pattern; `REVERSE` is this
device's direction and learnable as the reverse target. `COPY`, `PASTE`, `CLEAR` and `REVERSE` all work on a drum
machine's hit masks as well as on a 303's steps.

**`RANDOM`** holds **`REPEAT RANDOM`** and **`BARS`** in its top row on the same inset visual band as an LFO box's dials
(7 design px below the top edge, 42 design px tall), and its bottom row is right-aligned: **`NOW`** (generate a random
pattern now) under `REPEAT RANDOM` at the same key height, with **`DENSITY`** and the **scale** arrow picker (`AMOUNT` on a
CHOPPER) in equal cells to its right — the picker a 42 px arrow selector whose well prints the scale's short name beside
`SCALE` (`CHROM` at launch), the two arrows wrapping all sixteen scales. On every face with a scale, a small **`KEY`** toggle
sits at the bottom-left of the heading column under the `RANDOM` title: it is unavailable (painted dim and face-inert) while
the song key is `OFF`, and lit while the device follows the key. With `KEY` on and a song key set, the scale picker is
replaced by a **`FORCE NOW`** key in the same cell, and `NOW`, `REPEAT RANDOM` and played notes follow the song key instead
of the device's own `SCALE`; with `KEY` off, the scale picker returns and everything behaves as before. Each device
keeps its own `DENSITY`, `SCALE`, mode and `KEY`, saved with it; a new device starts on `50%`, `CHROM`, `POLY` and `KEY` off.
On the seven chord-generating faces (`POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY` and `CORGY`) the small mode key
sits in the heading column immediately right of `KEY`, reading `POLY` (unlit, the default) or `MONO` (lit); it is
MIDI-learnable as the device-scoped `ROLL MODE` toggle, and `ACID`, `SAMPLER`, `DRUMS` and `CHOPPER` have no mode key. On
`DRUMS` the bottom-right cell holds **`SWAP`** instead of a scale picker, and a small **`RESET`** key sits at the bottom-left
of the heading column with no `KEY` or mode key; `DENSITY` is dimmed and face-inert while `SWAP` is lit. A `CHOPPER` also has
no `KEY` toggle or `FORCE NOW`: its slices are not pitched. Every `RANDOM` box control is learnable as a device-scoped
target: `REPEAT RANDOM`, the mode key, `SWAP` and `KEY` are toggles, `SWAP RESET` and `FORCE NOW` are triggers, `BARS` and
`SCALE` are selectors, `DENSITY` is a dial, and `NOW` is a trigger; no shipped template maps them.

The heading-column spare keys — `COPY`, `PASTE`, the CHOPPER's `RESET`, `KEY`, the mode key, `SWAP RESET` and the drum
`RESET` — sit on the same bottom line as the bottom-row large keys (`CLEAR`/`REVERSE`, `NOW`/`SWAP` and the `DEVICE`
box's face keys), so their bottom borders align.

The pitched faces that use the sampler's boxes — `SAMPLER`, `POLYSAMPLER`, `FM`, `TEXZY`, `RE-PLAYER` and `CHOPPER` — put
their `ADSR`, `LFO1` and `LFO2` boxes in the row beneath their tone dials, `ADSR` first like the mixer's three effect boxes
([`26-the-sampler`](26-the-sampler.md)); each LFO box puts its shape and destination keys on the left under the heading,
`RATE`, `DEPTH` and `RETRIG` across the middle, and an `ON`/`OFF` switch on the right (`ON` lit at launch; off gives zero
modulation while the phase keeps running, and turning it back on resumes). The
`DEVICE`, `PATTERN` and `RANDOM` keys are 42 px tall, the same visual band as the LFO dials, and the dials and their
captions keep their own height.

On `DRUMS` the grid ends ten design px above the same three boxes; the same three sections, the `GRID` selector and the
drum `SWAP`/`RESET` pair are all there, with the drum `DEVICE` box holding the kit picker and `TR`.

In every recessed value well the value is printed in the accent ink and its caption in the dim silk. A control at its
neutral setting dims its value to the dim silk instead — `+0` on `TR` or `OCT` (and `OCT` on silence), `1/16` on
`GRID` and `OFF` on the song key — while every other value — a moved `GRID`, `BARS`, `SCALE`, a chosen song key, the drum
filter and the Corgy/Ceazy pickers — wears the accent ink.

## The bottom action row

![The bottom action row](img/switches.png)

One row of seven keys spans the bottom on every face, left to right: **`BANKS`**, **`SAVE`**, **`MIX`**, **`ROLL`**,
**`STEP`**, **`LEARN`**, **`TIMELINE`**. `BANKS` opens the bank browser with its `search` field, chips and `PREV`/`NEXT`
`PAGE n / m` pager ([`12-songs-and-demos`](12-songs-and-demos.md)),
`SAVE` writes the session to disk, `MIX` swaps the knobs, the performance row and the step keys for the mixing console
([`24-the-mixer`](24-the-mixer.md)), `ROLL` opens the piano roll on a roll machine, `STEP` turns on the mode where the
computer keyboard types a line instead of playing it (and, on a drum machine, where a GM drum MIDI note writes a hit),
`LEARN` is how a MIDI controller gets taught a control ([`14-midi`](14-midi.md)), and `TIMELINE` opens the timeline
view ([`30-song-and-timeline`](30-song-and-timeline.md)); while the timeline view is open that last key reads `DEVICE`
and returns to the device view. `Shift+Q` toggles between them. `ROLL` is greyed out and inert on `ACID`, `SAMPLER` and `DRUMS`.
`COPY` and `PASTE` sit in the `PATTERN` box's spare keys ([`21-copy-and-paste`](21-copy-and-paste.md)), and `CLEAR` and
`REVERSE` in its bottom row; the old `BANK` and `PATTERN` engravings are gone.

## The second face

Everything above is the 303's face. A `DRUMS` device draws its own middle on the same bands: the seven dials become
the selected voice's, the filter is an arrow picker, and a sixteen-row grid takes the bottom of the knob band and the
step band, ending ten design px above the three boxes. The selected voice is the lit
row in the grid — the face prints no caption above its dials — and the kit's name is in the `DEVICE` box's kit picker, on
the device's hover tip and on the card's `KIT` row. The strip, the top strip, the bottom action row and the theme are the
same, and so is a drum machine's: it wears a `COLOUR` like any device. Its `PATTERN` box holds `GRID`, `SHUFFLE`,
`CLEAR`, `REVERSE`, `COPY` and `PASTE`; its `RANDOM` box holds `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SWAP` and
`RESET`. [`22-the-drum-machine`](22-the-drum-machine.md) is that face.

**A `SAMPLER` is the third face**, and the nearest to the 303's: the same six tone knobs plus the `ZONE` selector in place of the waveform switch, the
same step row and bottom action row, one row of three effect-style boxes beneath its tone dials — `ADSR` first, then `LFO1` and
`LFO2`, each LFO box with its shape and destination keys on the left under the heading, `RATE`, `DEPTH` and `RETRIG`
across the middle and an `ON`/`OFF` switch on the right (`ON` lit at launch) — its patch select in the top row of the
`DEVICE` box, its `STRETCH` key in that box's bottom row (off at launch), reading `TAPE` while dark and `STRETCH` while
lit, with its `QUALITY` key (`LIVE` lit at launch) immediately right of it, the `PATTERN` box in the middle and the
`RANDOM` box at the right ([`26-the-sampler`](26-the-sampler.md)).

The remaining faces — `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY` — keep the same strip,
top strip, performance row and bottom action row while drawing their own knobs, boxes and editor above them; each has its own
page in this book.

## The panel is one piece, and it scales

Everything above is drawn on a face designed at 980 × 670 and scaled as a single piece to the window, between 0.65× and
1.6× — so a small window shows the same machine, smaller, and a large one shows it larger, never reflowed and never
rearranged. The screenshots in this book show it at its design size.

Two consequences worth knowing: a window dragged small does not hide controls, it shrinks them, so the answer to "where
did the `STEP` key go" is never "off the edge"; and a knob's sweep is the same 180-pixel pull at any window size — only the
knob's size changes — so "a third of the way" means the same thing small and large.

[`05-the-three-cards`](05-the-three-cards.md) covers the cards that open over this face: help, settings, songs, a device's card,
a drum machine's kit browser, and the picker.
