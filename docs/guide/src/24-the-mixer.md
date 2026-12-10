# The mixer

![The mixer: four channel strips and a master, and the effects band under them](img/mixer.png)

The rack has a mixing console behind it. **`MIX`** — the last key in the switch row — swaps the tone knobs, the performance
row and the step keys for it, and `MIX` again puts them back. Everything above and below stays where it is: the song's name,
the tempo, the pattern and the transport are still there while you mix.

The 406 pixels the three bands took — the knob row, the performance row and the step keys — hold the console instead: one
**channel strip** per machine in the rack, a **master** column pinned to the panel's right edge, and, under them, the
**effects band**: three columns, `REVERB`, `DELAY` and `EQ` ([`25-the-effects`](25-the-effects.md)).

A rack of one, two or three machines keeps the strips four wide and leaves the dark face at the right of the last strip: a
console with unused channels, which is what it is.

## A channel strip

Each strip is the machine the strip band already has, seen from the bus end:

- the machine's **name**, the same cell the strip band lights — hovering it says what a strip is;
- a **fader** and its **meter**;
- **`PAN`**;
- four sends, **`VERB`**, **`GLB`**, **`DLY`** and **`GDL`**;
- **`PRE`** and **`POST`**, the pair that says where **every send from this strip** is taken;
- **`MUTE`**, at the foot of the strip.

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

Each strip has **four places to send it**, and each is a knob whose send amount *is* the mix — every one of these effects
is completely wet, so there is no dry/wet control to hunt for:

- **`VERB`** feeds the strip's **own** reverb: the `REVERB` column's track row, under the strips. It belongs to that
  machine, and it dies with it.
- **`GLB`** feeds the **one shared** reverb every strip sends into: the `REVERB` column's global row.
- **`DLY`** feeds the strip's **own delay**: the `DELAY` column's track row.
- **`GDL`** feeds the **one shared** delay: the `DELAY` column's global row.

All four are taken at the **same tap**, and the pair below the send row is what decides where that is — one switch for the
strip, because the strip has room for one. (A DAW gives each send its own; that is the wishlist's, and
[`25-the-effects`](25-the-effects.md) says why the face does not.)

### `PRE` and `POST`

`PRE` and `POST` are **one switch drawn twice**: they say where **every send this strip has** is taken — `VERB`, `GLB`,
`DLY` and `GDL` alike.

| The pair | Every send is taken |
|---|---|
| `POST` lit | after the fader and after the mute — a send follows the fader down, and it dies with the mute |
| `PRE` lit | before the fader and **after** the mute — pulling the fader down leaves the send where it is; muting the strip takes it away |

`PRE` is what a send *before the fader* means on a console: the fader is your hand on the channel, and a send taken before
it does not move when you move that hand. The **mute** is not the fader — it is the switch that says this strip is silent
— so it takes everything, `PRE` or `POST`. A muted strip feeds nothing.

**Muting a strip stops it feeding a reverb; it does not empty one.** Its dry sound, all four of its sends and its meter go
— there is no key that keeps a muted strip feeding anything — and the tail that is already in the room keeps ringing until
it decays. If you want silence, `MUTE` is the control. If you want the room to keep being fed while the machine goes quiet,
leave the strip unmuted and pull its **fader** down: with `PRE` lit the sends do not follow the fader.

## The reverbs

The `REVERB` column of the band is two rows, each with the same three knobs and its own `ON` key:

| Knob | What it does |
|---|---|
| `SIZE` | how long the room rings: small and tight at the left, a long bright plate at the right |
| `DAMP` | how dark the tail is — the air being absorbed |
| `PRE-DELAY` | how far behind the note the tail starts, up to 100 ms |
| `ON` | whether the reverb runs at all |

**`TRACK REVERB`** is the **selected strip's** own reverb, and the strip's name is printed under the heading so you can see
whose room you are shaping. Click another strip and the row is that machine's; each of the four keeps its own settings.

**`GLOBAL REVERB`** is the rack's: one room for every machine, with its own three knobs and its own `ON`.

The other two columns of the band are the **EQ** and the **delay**, and they have a page of their own:
[`25-the-effects`](25-the-effects.md).

An `ON` you switch off clears the reverb's tail at once — no ghost when it comes back — and a reverb that is off, or whose
tail has died, costs nothing at all.

A tail outlives an unrelated change: adding or removing another machine never cuts a ringing room. When the machine a track
reverb belongs to **is** removed, its tail fades out over 50 ms and is gone — a removed machine is already silent, and a
room hanging on after it would be a sound with nothing behind it. To keep a room ringing, `MUTE` the strip instead.

## The master

The column at the right wall is the rack's own: the **output meter** and the **master fader**.

The master is one gain over both channels, applied after every strip and every return — both reverbs, both delays, the
rack's EQ — and before the ceiling. It is saved with the song the way everything else here is.

The output is protected by a **linked limiter**: it reads the louder of the two channels, sample by sample, and turns both
down by the same amount, so a peak on one side can never shift the image. At unity and with every send shut, the ceiling
behaves exactly as it did before the console existed.

## A mono output device

The machines are mono and the console is stereo, from the pans and the reverbs' wide returns. On a device with two or more
channels the two sides go out as they are. On a **one-channel** device they are folded down — the two sides averaged — so a
centred console sounds as it always did, and a hard-panned strip sits 6 dB lower there than it does in stereo. That is what a
fold-down costs, and it is what any console does.

## What is saved

Every position on this face travels with the song and with a rack file: each machine's pan, its four sends, `PRE`/`POST`,
its own reverb's four, its EQ's four and its delay's six; and the rack's master, its shared reverb, its EQ and its delay.
A song written before the console existed opens with every send shut, every pan centred and the master at unity — the
sound it had, and one written before this round opens with every band flat and both delays off, which is the same sound.

Three things the console does not do yet: a machine's **drum voices** are not separately sendable — the whole machine is one
strip — no control here can be taught to a controller, and a track cannot choose *which* effects it runs: every strip has
both of them. All three are rounds of their own, recorded where the project keeps them.

## Elsewhere

- **`MUTE` on a strip is the same switch as the strip band's `M`** and the same one the device card shows
  ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)).
- **The `VOLUME` knob and the fader are one control** ([`06-the-knobs`](06-the-knobs.md)).
- **`Escape`** gives the console up when there is no card to close first, exactly as `MIX` does.
- **The meters repaint sixty times a second while the console is up** and five times a second otherwise, which is the one
  place on the panel where motion is the point.
- **Every control on this face explains itself on hover**, like the rest of the panel ([`13-settings`](13-settings.md)).
