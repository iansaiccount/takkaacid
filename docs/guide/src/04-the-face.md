# The face

![The panel, a first run](img/first-sound.png)

Seven bands, top to bottom. Read them in the order your eye meets them and the whole machine is named.

## The strip

![The strip: two rows of four slots, filled cells and empty slots, and the add key](img/strip.png)

The band the panel gained, and the only one that is about the rack rather than about the device on it. It is **62 design px**
high — two rows of four 30 px slots with a 2 px gap — and every slot is always drawn: the devices in the rack fill the slots
first, row by row (the first four across the top row, the next four across the bottom), and the rest are recessed `EMPTY SLOT`
cells that open the add-device picker on a click. A filled cell carries its name, a lamp while it runs, its `S` solo, its `M` mute,
its `KEY LOCK` and `AUTO LOCK` icon keys, and the selected cell's border and caret; `+` at the right wall, full height,
adds another. [`18-a-rack-of-devices`](18-a-rack-of-devices.md) is that page.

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
- **The tempo stepper** beside the pattern readout: a small `-` and `+` stacked at the number's left, a BPM at a press.
- **Two readouts** at the right: the pattern that is playing (`A1` … `H8`), and the tempo in BPM. Both are seven-segment
  displays, and both answer the pointer: hover one and it says what it is.

## The knob row

![The knob row](img/knob-row.png)

Seven knobs, in the order the panel draws them: **SAW** (the wave), **TUNING**, **CUT OFF**, **RESONANCE**, **ENV MOD**,
**DECAY**, **ACCENT**. They share one face height and caption baseline with the `ZONE`/`ALGO` selectors on the sampler and FM faces, so the
row reads as one strip with no dial crowding its neighbour. [`06-the-knobs`](06-the-knobs.md) takes them one at a time.

## The performance row

The things you reach for while the line is running: **`OCT -`** and **`OCT +`** to move the whole line an octave,
**`CLEAR`** to empty the pattern (in two clicks), the **`SHUFFLE`** knob, and a bordered **`RANDOM`** section at the right
holding **`NOW`** (generate a random pattern now) with the **`DENSITY`** and **`SCALE`** dials in its bottom row — the
last printing the scale it is sitting on (`CHROM` for chromatic).
[`10-performance-row`](10-performance-row.md) is that page.

The band is **112 design px** tall: an upper row of face keys 44 px high, a 6 px gap, and the **62 px shared row** at the
bottom, whose left cluster holds `OCT -`, the octave well, `OCT +`, `CLEAR` and `SHUFFLE` exactly where the 303 has them.
The right of the band is the bordered **`RANDOM`** box — **one LFO box wide (312 design px) and two LFO boxes high (112)**,
flush with the band's right wall and its top and bottom. Its title `RANDOM` is in the top-left corner; its **top row**
carries `REPEAT RANDOM` and `BARS` on the same inset visual band as an LFO box's dials (7 design px below the top edge,
42 design px tall), and its **bottom row** is right-aligned: `NOW` sits under `REPEAT RANDOM` at the
same key height, with `DENSITY` and the scale dial (`AMOUNT` on a CHOPPER) in equal cells to its right. Every non-drum face has the box; `DRUMS` has no performance row and no `RANDOM` box. The upper row
left of the box holds each face's own keys: the CHOPPER's `SPEED`/`STRETCH` mode key at the far left with its `QUALITY` key
(`HI-Q` dark at launch, `LIVE` lit) immediately right of it and its `RESET` key immediately left of the `RANDOM` box; the
sampler's and PolySampler's `STRETCH` key at the far left (off at launch), reading `TAPE` while off and `STRETCH` while
lit, with its `QUALITY` key (`LIVE` lit at launch)
immediately right of that; and `REPITCH`/`RESTART`/`STRETCH` at the left on a RE-PLAYER with its `QUALITY` key fourth. A
sampler and FM machine put their `ADSR`, `LFO1` and `LFO2` boxes in the row beneath their tone dials, `ADSR` first like the
mixer's three effect boxes ([`26-the-sampler`](26-the-sampler.md)); each shared LFO box puts its shape and destination keys
on the left under the heading, `RATE`, `DEPTH` and `RETRIG` across the middle, and an `ON`/`OFF` switch on the right (`ON`
lit at launch; off gives zero modulation while the phase keeps running, and turning it back on resumes). The sampler's patch
select sits in the open middle of the shared performance row, between the left cluster and the `RANDOM` box. The
performance-row and switch-row keys use the same compact 44 px height as the bottom transport row; the dials and their
captions keep their own height.

## The step row

![The step row](img/step-row.png)

One key per step of the bar — sixteen at `1/16`, twelve at `1/8T`, thirty-two at `1/32` ([`23-pattern-grids`](23-pattern-grids.md)) —
each printing its note (`A1`, `C2`, `E1`, or `--` for a rest), and a row of small LEDs above: one
lit while that step is playing or holds a note, and ringed when the step is accented. The step you have selected wears an
amber outline around the whole key.

In the corner of each keycap, its number, 1 to the bar's last step. An amber bar under a keycap means slide; the `>` beside the note says it will
really glide into the next step. A slide whose next step is a rest keeps the bar but drops the arrow, because there is
nothing for it to glide into.

## The switches

![The switches](img/switches.png)

The switches row has ten entries (`SONG` between `ROLL` and `MIX`; `ROLL` shows only on a roll machine). **`COPY`** and
**`PASTE`** move the pattern through the clipboard ([`21-copy-and-paste`](21-copy-and-paste.md)), **`SAVE`** writes the
session to disk, **`BANKS`** opens the bank browser, **`STEP`** turns on the mode where the computer keyboard types a line
instead of playing it, **`SONG`** opens the timeline ([`30-song-and-timeline`](30-song-and-timeline.md)), and **`MIX`** swaps
the knobs, the performance row and the step keys for the mixing console ([`24-the-mixer`](24-the-mixer.md)). **`BANK`** and
**`PATTERN`** remain engraved and silent; the bank is moved from the keyboard or a learned controller instead
([`11-the-bank`](11-the-bank.md)).

## The transport

![The transport](img/transport.png)

**`REVERSE`**, **`TRANS -`** and **`TRANS +`** with the transpose's own readout between them, **`GRID`** and the grid's readout, and
**`LEARN`**. `REVERSE` is this device's direction and the transpose pair moves **the device on the panel** — the readout
between the two keys is that device's, and a second machine keeps its own; `LEARN` is how a MIDI
controller gets taught a control ([`14-midi`](14-midi.md)). The deck above is the transport
([`09-playing`](09-playing.md)); this row is the performance.

## The second face

Everything above is the 303's face. A `DRUMS` device draws its own middle on the same seven bands: the seven dials become
the selected voice's and give up the bottom of their band to a sixteen-row grid, which runs down through the performance
and step bands to the switches row. The selected voice is the lit row in the grid — the face prints no caption above its
dials — and the kit's name is on the device's hover tip and the card's `KIT` row. The strip, the top strip, the switches row and the transport row are the same, and so is
the theme — a drum machine wears a `COLOUR` like any device. [`22-the-drum-machine`](22-the-drum-machine.md) is that face.

**A `SAMPLER` is the third face**, and the nearest to the 303's: the same six tone knobs plus the digital `ZONE` selector in place of the waveform switch, the
same step row and switches, one row of three effect-style boxes beneath its tone dials — `ADSR` first, then `LFO1` and
`LFO2`, each LFO box with its shape and destination keys on the left under the heading, `RATE`, `DEPTH` and `RETRIG`
across the middle and an `ON`/`OFF` switch on the right (`ON` lit at launch) — its `STRETCH` key at the far left of the
band's upper row (off at launch), reading `TAPE` while dark and `STRETCH` while lit, with its `QUALITY` key (`LIVE` lit at launch) right beside it, its patch select in the open
middle of the shared performance row, the `RANDOM` box at the band's right, and the 303's own left cluster under them
([`26-the-sampler`](26-the-sampler.md)).

## The panel is one piece, and it scales

Everything above is drawn on a face designed at 980 × 670 and scaled as a single piece to the window, between 0.65× and
1.6× — so a small window shows the same machine, smaller, and a large one shows it larger, never reflowed and never
rearranged. The screenshots in this book show it at its design size.

Two consequences worth knowing: a window dragged small does not hide controls, it shrinks them, so the answer to "where
did the `STEP` key go" is never "off the edge"; and a knob's sweep is the same 180-pixel pull at any window size — only the
knob's size changes — so "a third of the way" means the same thing small and large.

[`05-the-three-cards`](05-the-three-cards.md) covers the cards that open over this face: help, settings, songs, a device's card,
a drum machine's kit browser, and the picker.
