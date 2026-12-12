# The effects

![The effects band: three columns — two slots and the EQ — each with the track's row over the rack's](img/mixer.png)

Under the channel strips is the **effects band**, and it is three columns wide. The first two are **slots**; the third is the
strip's **`EQ`**. Each column has two rows — the **selected track's**, over the **rack's** — so four slot instances and both EQs
are visible at once, and nothing is hidden behind a page.

A slot is a **place**, not an effect: it holds one of six kinds, and you choose which. That is what keeps the band the same size
whatever you pick — every kind is three knobs and an `ON`, and at most two keys — so choosing a different effect redraws the
captions rather than moving the console.

The band is the console's, so this page assumes the strips above it ([`24-the-mixer`](24-the-mixer.md)): a track row is the strip
the strip band lights, and a global row is the rack's own instance.

## Choosing what a slot holds

**The heading is the door.** A click on it — `TRACK CHORUS`, `GLOBAL DELAY`, whatever that row is — opens the **picker** for that
row: a card over the band with one row per kind and the slot's current kind lit. Picking a row makes that slot that kind and closes
the card; `CLOSE`, `Escape` and a click outside the card put it away without changing anything.

![The effect picker: the kinds a slot can hold, with the one it holds now lit](img/effect-picker.png)

**The knobs stay where you are.** A kind change writes the kind and nothing else: the three positions and the two keys are exactly
where the previous kind left them. Switch a slot from `CHORUS` to `PHASER` and back and you get the positions you left, both times
— which, for a kind whose captions are different, means the *positions*, not the old meaning.

**The tail is cut.** What a slot was holding is emptied when its kind changes, so a delay that was ringing stops on the block the
picker closes. That is the one deliberate cut this console makes, and it is what stops a ghost: switching back finds the knobs
where you left them and the line empty.

Hovering a heading explains the door and names the kind that row holds; hovering a knob explains what that kind's knobs do.

## The six kinds

| Kind | What it is | Its three knobs | Under the heading |
|---|---|---|---|
| `REVERB` | a room | `SIZE`, `DAMP`, `PRE-DLY` | — |
| `DELAY` | an echo that follows the tempo | `TIME`, `FDBK`, `TONE` | `FREE`/`SYNC`, `PING` |
| `CHORUS` | a short modulated delay: one machine made to sound like two | `RATE`, `DEPTH`, `TONE` | — |
| `DRIVE` | a wave-shaper: parallel dirt under the dry | `DRIVE`, `TONE`, `BIAS` | — |
| `PHASER` | four swept notches: the chorus's swooshing counterpart | `RATE`, `DEPTH`, `FDBK` | — |
| `CRUSH` | a defect by design: fewer bits and a slower sample rate | `BITS`, `RATE`, `TONE` | — |

Every kind is wet: its send knob *is* the mix, because there is no dry signal inside the effect to blend it against.

### `REVERB`

The room every mix reaches for first.

| Knob | What it does |
|---|---|
| `SIZE` | how long the room rings: small and tight at the left, a long bright plate at the right |
| `DAMP` | how dark the tail is — the air being absorbed |
| `PRE-DLY` | how far behind the note the tail starts, up to 100 ms |
| `ON` | whether the room runs at all |

An `ON` you switch off clears the tail at once — no ghost when it comes back — and a room that is off, or whose tail has died,
costs nothing at all.

A tail outlives an unrelated change: adding or removing another machine never cuts a ringing room. When the machine a track's room
belongs to **is** removed, its tail fades out over 50 ms and is gone — a removed machine is already silent, and a room hanging on
after it would be a sound with nothing behind it. To keep a room ringing, `MUTE` the strip instead.

### `DELAY`

A dub echo: an echo you send to, one line per slot.

![The band's middle column holding a delay, both rows: TIME, FDBK and TONE, with SYNC and PING side by side under each heading](img/delay-column.png)

| Knob | What it does |
|---|---|
| `TIME` | how far apart the repeats are |
| `FDBK` | how many of them there are |
| `TONE` | how dark each pass comes back |
| `FREE` | whether `TIME` is a free time rather than a division of the tempo |
| `PING` | whether the repeats alternate between the two sides |
| `ON` | whether the echo runs at all |

`TIME` is normally a **division of the tempo** — `1/16`, `1/8T`, `1/8`, `1/8.`, `1/4`, `1/4.`, `1/2` — so the echo stays with the
music when you change the tempo. The knob steps from one division to the next; drag it and it clicks onto each in turn.
**`FREE`** swaps that for a time in milliseconds, and the knob keeps the position it was in, so turning `FREE` on and off does not
lose your place. The key is the mode it is in: it reads `SYNC` while `TIME` is a division of the tempo and `FREE` once it is a free
time.

A tempo change or a division turn **bends** the tail rather than clicking: the line's read pointer slides to its new length instead
of jumping. The echo wobbles for a moment while it moves, which is what a tape delay does when you change its speed.

`FDBK` stops short of running away. Every repeat is quieter than the one before it, at every setting, and a delay always decays —
loud, but it decays. (A delay that can settle into a howl of its own is a round of its own, recorded where the project keeps its
ideas.)

`TONE` is a filter **inside the loop**, so each pass comes back darker than the last and the repeats sink away instead of piling up.
There is a fixed high-pass as well, so the echo never muddies the bass.

**`PING`** throws the repeats across the image: the first comes back on one side and the next on the other.

Switching a delay off **fades its return over a moment** and then clears the line. A repeat is a discrete event, so cutting one is
the one click a delay can make; the fade is too short to hear as a fade and long enough not to click. Off still means silence
within a blink, and switching it back on cannot replay the tail it was holding.

(A reverb is different: its `ON` off stops it at once. A tail that is diffuse enough to be a room is diffuse enough to be cut.)

### `CHORUS`

A short modulated delay — up to about 20 ms — read from one line by two taps, the right side's sweep a quarter of a cycle behind
the left's. One machine sounds like two, and the strip's mono send comes back wide.

| Knob | What it does |
|---|---|
| `RATE` | how fast the sweep drifts, 0.05 to 8 Hz — the same knob the phaser has |
| `DEPTH` | how far the tap swings either side of its centre, up to ±10 ms |
| `TONE` | a filter on what comes back, to take the fizz off the shimmer |

`DEPTH` at zero is a fixed very short delay — a comb rather than a chorus — so the knob is the movement itself. The two sides
differ by up to a quarter cycle of the sweep, which is the width; there is no separate width control because there is nothing else
to decide.

A chorus has no feedback and no tail: switching it off is silence at once, not a fade.

### `DRIVE`

A wave-shaper, fed by a send and returned wide, so it sits **under** the dry — parallel dirt rather than a distortion in line with
the fader.

| Knob | What it does |
|---|---|
| `DRIVE` | gain into a soft clip: a warm edge at the left, a wall further up |
| `TONE` | a filter after the clip — the only control that takes the fizz off without changing how hard it bites |
| `BIAS` | offsets the signal before the clip: a symmetric clip makes odd harmonics only, and the offset brings the evens, which is the difference between a grinder and a valve |

The return is normalised the way the 303's own `DRIVE` stage is — a full-scale signal comes back at about full scale however hard
it was driven — and the bias's constant is blocked after the clip, so no DC reaches the bus.

### `PHASER`

Four first-order allpasses per side, summed with the input: the sum cancels wherever the chain's phase turns over, so the notches
sweep as the chain's corner moves. The swoosh to the chorus's shimmer.

| Knob | What it does |
|---|---|
| `RATE` | how fast the notches travel — the chorus's `RATE`, in hertz |
| `DEPTH` | how far the sweep travels either side of its centre, in octaves; at zero the notches stand still |
| `FDBK` | feeds the chain back into itself, which sharpens the notches into a whistle |

The right side's sweep runs a quarter cycle behind the left's, so a mono send comes back as two sweeps.

### `CRUSH`

Deliberately ugly, and the one effect in the catalogue that is a defect by design.

| Knob | What it does |
|---|---|
| `BITS` | how many bits a sample may be stored in: four at the bottom, sixteen — clean — at the top |
| `RATE` | holds each sample for a multiple of itself: one at the bottom, sixty-four at the top, which is a 750 Hz sample rate |
| `TONE` | a filter after both, for the cases where the fizz is the point but the hiss is not |

The hold is what turns a quantiser's noise into aliasing, and it is the one the delay's feedback loves.

## The EQ

The thing every mix reaches for first: broad strokes and no menus.

| Knob | What it does |
|---|---|
| `LOW` | a shelf under the bass, cornered at 120 Hz |
| `MID` | a bell on the boxy middle, 1 kHz |
| `HIGH` | a shelf over the bite, cornered at 6 kHz |
| `ON` | whether the strip is filtered at all |

Each gain is **15 dB either side of flat** and flat is exactly the middle of its travel. Centred, a band is a *bypass* and not a very
small EQ: three centred knobs filter nothing at all, which is why a song written before the console existed sounds exactly as it
did.

The **track's EQ is at the top of the strip**, before the fader and before every send, so what you shape is what the strip sends as
well as what it plays. The **rack's EQ is at the end of the console** — after every return, before the master fader — so it shapes
the rooms, the echoes and the console's own characters too. That is what makes it the master's tone rather than a fifth strip's.

### Why the gains are gentle

A gain knob that jumped would click: a filter whose coefficients step is a discontinuity, and on a shelf it is audible however fast
the blocks are. So a band's gain **slides** to whatever the knob says, and a sweep sounds like a control being turned. Drag `LOW`
from the middle to the top and listen to the bottom of the mix arrive rather than jump.

## The four sends

Each strip has **four places to send it**, and each is a knob whose send amount *is* the mix — every kind is completely wet, so
there is no dry/wet control to hunt for:

| Knob | Feeds |
|---|---|
| `TRK1` | the strip's **own** first slot: the `SLOT 1` column's track row. It belongs to that machine, and it dies with it |
| `GLB1` | the **one shared** first slot every strip sends into: the `SLOT 1` column's global row |
| `TRK2` | the strip's **own** second slot: the `SLOT 2` column's track row |
| `GLB2` | the **one shared** second slot: the `SLOT 2` column's global row |

A caption names a **slot**, never a kind: choosing a different effect never renames a send, and `TRK1` keeps meaning "this strip's
first slot" whether that slot is a room, a chorus or a crusher.

All four are taken at the **same tap**, and the pair below the send row is what decides where that is — one switch for the strip,
because the strip has room for one. (A DAW gives each send its own; that is the wishlist's, and this page says why the face does
not.)

### `PRE` and `POST`

`PRE` and `POST` are **one switch drawn twice**: they say where **every send this strip has** is taken — `TRK1`, `GLB1`, `TRK2` and
`GLB2` alike.

| The pair | Every send is taken |
|---|---|
| `POST` lit | after the fader and after the mute — a send follows the fader down, and it dies with the mute |
| `PRE` lit | before the fader and **after** the mute — pulling the fader down leaves the send where it is; muting the strip takes it away |

`PRE` is what a send *before the fader* means on a console: the fader is your hand on the channel, and a send taken before it does
not move when you move that hand. The **mute** is not the fader — it is the switch that says this strip is silent — so it takes
everything, `PRE` or `POST`. A muted strip feeds nothing: either way, the **mute takes it away**.

**Muting a strip stops it feeding its slots; it does not empty them.** Its dry sound, all four of its sends and its meter go —
there is no key that keeps a muted strip feeding anything — and the tail that is already in the room keeps ringing until it decays.
If you want silence, `MUTE` is the control. If you want the room to keep being fed while the machine goes quiet, leave the strip
unmuted and pull its **fader** down: with `PRE` lit the sends do not follow the fader.

## Where the effects sit

```
machine ─► EQ ─┬─► mute ─┬──────────────► every send, when the pair says PRE
               │         │                 (TRK1, GLB1, TRK2, GLB2)
               │         ├─► meter (post-mute, pre-pan)
               │         └─► fader ─┬────► every send, when it says POST
               │                    └────► dry × pan
```

and at the master:

```
every strip's dry ─┐
slot 1 return ─────┤
slot 2 return ─────┼─► master sum ─► GLOBAL EQ ─► the rack's two slot returns ─► master fader ─► linked limiter ─► out
rack returns ──────┤
dying tails ───────┘
```

A rack slot does not feed another: the rack's first slot is not sent to its second, and neither is fed to itself. The returns meet
at the master and nowhere else, and the rack's own two come back **after** its EQ, so the master's tone shapes the console's
characters before they are summed.

## Eco

Two seconds of delay line instead of three and a fifth is a **settings switch**, not a control in the mix: **`ECO`** in the
settings card ([`13-settings`](13-settings.md)). It saves about four megabytes across the rack, and because a two-second line cannot
hold the longest divisions at the slowest tempo, the synced `TIME` knob simply offers fewer of them. No detent promises a repeat the
line cannot play.

Toggling it reopens the audio stream — a moment of silence, once, when you ask for it — because the lines are cut to length when the
console is built, and never resized while it plays.

## What is saved

Every position on the band travels with the song and with a rack file: each of a machine's two slots (its kind, its `ON`, its three
positions and its two keys) and its four sends, its `PRE`/`POST` and its EQ; and the rack's master, its two slots, its EQ and its
sends' destinations. `ECO` travels with the session too, beside `TOOLTIPS` and `AUTOSAVE`, because it is a choice about the machine
and not about the mix.

A song written before the picker opens with **slot 1 = `REVERB` and slot 2 = `DELAY`**, at exactly the settings it had, and its four
sends where they were: the sound it had, in the console's new clothes. Nothing of its mix moves until you pick something.

## Elsewhere

- **The strips, the sends and the master** ([`24-the-mixer`](24-the-mixer.md)).
- **`ECO`, `TOOLTIPS` and `AUTOSAVE`** ([`13-settings`](13-settings.md)).
- **`Tab`**, the console's own key, is in the gesture table ([`20-reference`](20-reference.md)).
- **Every control on this face explains itself on hover**, and every word in [`20-reference`](20-reference.md).
