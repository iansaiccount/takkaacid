# The mixer

![The mixer: the channel strips and the master, and the effects band under them](img/mixer.png)

The rack has a mixing console behind it. **`MIX`** — one key in the bottom action row, between `SAVE` and `ROLL` — swaps
the tone knobs, the performance row and the step keys for it, and `MIX` again puts them back. **`Shift+Tab`** does the same from the keyboard, and only while no card is
up: a card takes the key first. Everything above and below stays where it is: the song's name, the tempo, the pattern and the
transport are still there while you mix.

The console spans from the top of the knob row to **four design px above the bottom action row**: one
**channel strip** per machine in the rack, a **master** column pinned to the panel's right edge, and, under them, the
**effects band**: three columns — two effect **slots** and the `EQ` ([`25-the-effects`](25-the-effects.md)).

The console is eight channels wide — nine columns of 100 design px at eight devices, eight channel strips plus the master —
whether the rack holds one machine or eight. A rack with fewer than eight machines leaves the unused channel boxes dark to
the right of the last strip, with the master pinned to the right wall: a console with unused channels, which is what it is.

## A channel strip

Each strip is the machine the strip band already has, seen from the bus end:

- the machine's **name**, the same cell the strip band lights — hovering it says what a strip is, and on a drum machine names the kit it is playing (`Kit: 808`);
- a **fader** and its **meter**;
- **`PAN`**;
- four sends, **`TRK1`**, **`GLB1`**, **`TRK2`** and **`GLB2`**;
- **`PRE`** and **`POST`**, the pair that says where **every send from this strip** is taken;
- **`SOLO`** and **`MUTE`**, side by side at the foot of the strip;
- **two icon lock keys** beneath them, the keyboard lock (its tip reads `KEY LOCK`) and the automation lock (`AUTO LOCK`), drawn as shapes rather than letters.

A strip is **322 design px tall**. Its name sits at the top; the fader and the meter share one row — 156 design px of
travel, the meter beside the fader; `PAN` sits beside them on the strip's right; the four sends are **two rows of two** —
`TRK1`/`GLB1` over `TRK2`/`GLB2` — each cell 39 design px tall so the send knobs are larger; and the key rows are
compact at the foot: `PRE`/`POST`, then `SOLO`/`MUTE`, then the two lock keys, which sit the same four design px above
the strip bottom border as the spare keys of an effects box. The heading spares of the large `DEVICE`, `PATTERN` and
`RANDOM` boxes sit on the bottom-row key line instead.

Clicking anywhere else on a strip **selects that machine** for the panel — the same click the strip band's cell takes — so
the lit cell above and the console can never disagree about which machine you are looking at.

### The fader is `VOLUME`

The fader is **not a second level**. It is the machine's own `VOLUME` ([`06-the-knobs`](06-the-knobs.md)), which the top
band's knob also moves: drag one and the other follows. That is why the console does not draw the top band's `VOLUME` knob —
two live views of one number on one screen is exactly the confusion the console exists to remove. The knob is back the
moment you leave.

The fader is a drag, relative like the knobs: up is louder, and a machine's level is the same number whichever face you
set it on. A fader dragged to the bottom is silence, exactly.

The **meter** beside it is the strip's own level — after the fader and after the mute, and before the pan — so a strip you
have silenced reads dark however loud it is playing underneath. Its fall-off is the panel's; the audio thread publishes one
number a block and the meter draws it.

### `PAN`

`PAN` is a balance with **unity at centre**: centred, the strip is exactly as loud as it has always been in both channels;
hard left, it is silent on the right. That is what lets a song written before the console load and sound the way it did.

A hard-panned strip carries 3 dB less total power than a centred one. That is physics rather than a taper: the alternative,
constant power with a 3 dB dip at centre, would quietly change the level of every song that ever left pan alone.

### The four sends

Each strip has **four places to send it**, and each is a knob. Every one of these effects is completely wet, so in `SEND` the knob
is how much of the strip goes into the effect — there is no dry/wet control to hunt for inside it:

- **`TRK1`** feeds the strip's **own** first slot: the band's first column, track row. It belongs to that machine, and it dies
  with it.
- **`GLB1`** feeds the **one shared** first slot every strip sends into: the band's first column, global row.
- **`TRK2`** feeds the strip's **own** second slot: the second column's track row.
- **`GLB2`** feeds the **one shared** second slot: the second column's global row.

A caption names a **slot**, never a kind, so choosing a different effect for a slot never renames a send.

`TRK1` and `TRK2` have a **second reading**: when their slot is **inserted** rather than sent, the same knob is that slot's wet/dry
mix, the strip's heading in the band says `(INSERT)` so you can see it, and the routing toggle under the track row's `ON` key
flips between `SEND` and `INSERT` without opening the picker card. `GLB1` and `GLB2` never change — the rack's slots cannot be
inserted ([`25-the-effects`](25-the-effects.md)).

All four are taken at the **same tap**, and the pair below the send row is what decides where that is — one switch for the
strip, because the strip has room for one. (A DAW gives each send its own; that is the wishlist's, and
[`25-the-effects`](25-the-effects.md) says why the face does not.)

### `PRE` and `POST`

`PRE` and `POST` are **one switch drawn twice**: they say where **every send this strip has** is taken — `TRK1`, `GLB1`,
`TRK2` and `GLB2` alike.

| The pair | Every send is taken |
|---|---|
| `POST` lit | after the fader and after the mute — a send follows the fader down, and it dies with the mute |
| `PRE` lit | before the fader and **after** the mute — pulling the fader down leaves the send where it is; muting the strip takes it away |

`PRE` is what a send *before the fader* means on a console: the fader is your hand on the channel, and a send taken before
it does not move when you move that hand. The **mute** is not the fader — it is the switch that says this strip is silent
— so it takes everything, `PRE` or `POST`. A muted strip feeds nothing to any of its four sends.

**Muting a strip stops it feeding the slots it sends to; it does not empty them.** Its dry sound, all four of its sends and its
meter go, and the tail that is already in the room keeps ringing until it decays. One thing is not a send and is therefore not
taken away: an **inserted** slot sits in the channel *before* the mute, so a muted strip keeps filling it — silently, because the
insert's output is muted with everything else, and that is why its tail is still there when you unmute
([`25-the-effects`](25-the-effects.md)). If you want silence, `MUTE` is the control. If you want the room to keep being fed while
the machine goes quiet, leave the strip unmuted and pull its **fader** down: with `PRE` lit the sends do not follow the fader.

### Solo and mute

`SOLO` and `MUTE` sit side by side at the foot of each strip, and both are chains. `SOLO` hears that strip and silences every
other strip in the mixer, without changing their manual `M` keys; a soloed strip is heard even when it was muted by hand. A
normal click on `SOLO` isolates that strip: it leaves just that strip soloed, or clears the solo when it is the only one soloed;
a `Shift`-click adds a strip to the solo chain, or removes only that strip when it is already in it. Every soloed strip is heard,
every other strip is silent; clearing solo restores the manual mutes, so every manual mute returns exactly as it was. `MUTE`
is clicked the other way round: a normal click on `MUTE` toggles only that strip's mute, muting it without changing any other
muted strip or unmuting it and leaving the rest muted; a `Shift`-click isolates it, muting that strip and unmuting every other
muted strip, or clearing it when it is the only muted one. Solo is a monitoring state: it is not saved with the song or
rack, and it suspends mute automation while it is on. It is also the `S` key on that device's cell in the strip above the panel
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)), and can be taught to a controller with `LEARN` or driven by a template like
the other strip controls.

### The two lock keys

Beneath `SOLO` and `MUTE` sit two small icon keys, the keyboard lock and the automation lock, drawn as shapes rather than
letters. They are the same two locks as the strip cell's keys above the panel
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)) and follow the same click rule as `S`: a normal click
isolates that strip in the chain, or clears it when it is the only device in it, and a `Shift`-click adds it to the
chain, or removes only that strip when it is already in it. Membership follows device numbers, so reordering the rack keeps the
chain on the same machines and removing one member leaves the rest. `KEY LOCK` pins notes from every open MIDI port and
from the computer keyboard to every device in the chain, overriding `NOTE FOCUS` and each device's `PORTS` and `CHANNEL`
filters but not a `CTRL ONLY` role; `AUTO LOCK` sends `FOCUSED` device-scoped controller mappings — and a focused
track-effect row — to every device in its chain, while explicit `DEV n` mappings and rack and global targets stay where
they were. With a chain other than just the device on the panel, the computer keyboard only auditions on every locked
pitched device and writes nothing into the selected machine's steps or roll. Both are live performance state: they are
not saved with the song or a rack file, and a rack or a song load clears both chains, while removing one device drops it
from them.

## The slots

The band's first two columns are **effect slots**, each with the same three knob cells, an `ON` and at most three keys,
whatever it holds — with a `1/2` page key on the three kinds that add a second page: `AMP` is six knobs over two pages,
`COMPRESSOR` puts `MAKEUP` alone on page 2, and `VOCODER` puts `RES` and `ATTACK` there — and a `1/3` page key on `MUTATOR`, whose nine
knobs span three pages (`1/3`, `2/3`, `3/3`). That is the point of the round: a slot is a place, and what sits in
it is chosen from a list of fifteen — `REVERB`, `DELAY`, `CHORUS`, `SHAPER`, `PHASER`, `CRUSH`, `COMPRESSOR`, `PUMP`, `MIDI DELAY`,
`CHORD`, `ARPEGGIATOR`, `AMP`, `VOCODER`, `ROBOT`, `MUTATOR` — in that order through the picker.

**The heading is the door.** It reads `TRACK <KIND>` or `GLOBAL <KIND>`, the strip's name is printed under the track row's so you
can see whose slot you are shaping, and a click on it opens the picker for that row. A kind change keeps the positions where
the previous kind left them and cuts the tail it was holding — `PUMP`, `AMP`, `ROBOT` and `MUTATOR` are the exceptions, resetting to their own
launch positions on a fresh pick.

The `EQ` column is not a slot: it is always there and always the same three bands.

The whole band — the fifteen kinds one by one, the picker, the sends and what a kind change does — has a page of its own:
[`25-the-effects`](25-the-effects.md), and the newest kind has its own at [`41-the-mutator`](41-the-mutator.md).

A slot's `ON` off stops it as its kind's own rule says — at once for a room, over a moment for an echo — and a slot that is off,
or whose tail has died, costs nothing at all.

**One key is a door.** A compressor's `SC` key opens the sidechain card, which picks the track its detector listens to, and a
vocoder's or robot's `MOD` key opens the sample browser for `SAMPLE` or the same card for `DEVICE`
([`33-the-vocoder`](33-the-vocoder.md), [`34-the-robot-voice`](34-the-robot-voice.md)); every other key on the band is a switch. The card, and what a key means, is [`25-the-effects`](25-the-effects.md)'s `SC` section.
A tail outlives an unrelated change: adding or removing another machine never cuts a ringing room. When the machine a track
reverb belongs to **is** removed, its tail fades out over 50 ms and is gone — a removed machine is already silent, and a
room hanging on after it would be a sound with nothing behind it. To keep a room ringing, `MUTE` the strip instead.

## The master

The column at the right wall is the rack's own: the **output meter** and the **master fader**.

The master is one gain over both channels, applied after every strip and every return — every slot's return, the rack's EQ — and
before the ceiling. It is saved with the song the way everything else here is.

**Automation on the global controls.** While a playing song drives a `MASTER` lane or a `GLOBAL` rack effect or rack EQ
target, the master fader and that `GLOBAL` dial, switch or `ON` key show the lane's driven value: a dial wears the circular
accent ring, the fader and keys a rectangular accent outline, and a continuous control's hover readout ends in
`(automated)`. The hand is refused outside a capturing recording pass; during a `RACK` `AUTO` + `SONG` recording pass the hand takes
over and the moves record into the rack lane. A strip's fader, `PAN`, sends and `TRACK` row controls do not show or follow the
song lane on this face.

The output is protected by a **linked limiter**: it reads the louder of the two channels, sample by sample, and turns both
down by the same amount, so a peak on one side can never shift the image. At unity and with every send shut, the ceiling
behaves exactly as it did before the console existed.

A small **clip lamp** at the top right of the master column lights for a moment when the mix went over full scale **before** the limiter — the limiter holds the output under the ceiling whether or not it clipped, so the lamp watches the sum before it.

## A mono output device

The machines are mono and the console is stereo, from the pans and the reverbs' wide returns. On a device with two or more
channels the two sides go out as they are. On a **one-channel** device they are folded down — the two sides averaged — so a
centred console sounds as it always did, and a hard-panned strip sits 6 dB lower there than it does in stereo. That is what a
fold-down costs, and it is what any console does.

## What is saved

Every position on this face travels with the song and with a rack file: each machine's pan, its four sends, `PRE`/`POST`, its two
slots (each kind, its routing, `ON`, positions, two keys, — on a compressor — the track its `SC` key listens to **and where that
key is taken**, before or after that track's fader, and — on a vocoder or robot — the name of its sample) and its EQ's
four; and the rack's master, its two slots, its EQ and its shared sends' destinations. A keyed slot travels by **device number**, not by
position, so a rack reloaded in a different order ducks from the same machine.
A document that does not carry a mix opens on the defaults: every send shut, every pan centred and the master at unity, with a
room in slot 1 and an echo in slot 2. The two lock
keys are not saved: they are live performance state, cleared by a rack or song load, and a removed device drops out of both
chains while the rest stay.

One thing the console does not do yet: a machine's **drum voices** are not separately sendable — the whole machine is one
strip. Two things left this list: a track can choose which effects it runs now, two slots each and the rack has two of its
own, and the strip and band controls, including `SOLO`, `KEY LOCK` and `AUTO LOCK`, are controller-learnable.

## Elsewhere

- **`MUTE` on a strip is the same switch as the strip band's `M`** and the strip cell's `M`
  ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)). The device card has no mute key.
- **The `VOLUME` knob and the fader are one control** ([`06-the-knobs`](06-the-knobs.md)).
- **`Escape`** gives the console up when there is no card to close first, exactly as `MIX` does.
- **The meters repaint sixty times a second while the console is up** and five times a second otherwise, which is the one
  place on the panel where motion is the point.
- **Learning a strip or band control.** Every strip control — fader, `PAN`, the four sends, `PRE`/`POST`, `SOLO`, `MUTE`,
  `KEY LOCK` and `AUTO LOCK` — teaches that strip's explicit `Device(n)` target whichever strip is selected; no shipped
  template maps either lock. A band knob, switch or `ON` teaches the
  explicit `TRACK FX`, `TRACK EQ`, `GLOBAL FX` or `GLOBAL EQ` row you clicked; clicking a band heading still sets the
  focused row for `FOCUSED` template and card bindings. EQ rows offer `ON` and its three knobs, with no switch targets
  ([`14-midi`](14-midi.md)).
- **Every control on this face explains itself on hover**, like the rest of the panel ([`13-settings`](13-settings.md)).
