# The effects

![The effects band: three columns — REVERB, DELAY and EQ — each with the track's row over the rack's](img/mixer.png)

Under the channel strips is the **effects band**, and it is three columns wide: **`REVERB`**, **`DELAY`** and **`EQ`**. Each
column has two rows — the **selected track's**, over the **rack's** — so both reverbs and both delays are visible at once
and nothing is hidden behind a page.

The band is the console's, so this page assumes the strips above it ([`24-the-mixer`](24-the-mixer.md)): a track row is the
strip the strip band lights, and a global row is the rack's one instance of that effect.

## The EQ

The thing every mix reaches for first: broad strokes and no menus.

| Knob | What it does |
|---|---|
| `LOW` | a shelf under the bass, cornered at 120 Hz |
| `MID` | a bell on the boxy middle, 1 kHz |
| `HIGH` | a shelf over the bite, cornered at 6 kHz |
| `ON` | whether the strip is filtered at all |

Each gain is **15 dB either side of flat** and flat is exactly the middle of its travel. Centred, a band is a *bypass* and not
a very small EQ: three centred knobs filter nothing at all, which is why a song written before the console existed sounds
exactly as it did.

The **track's EQ is at the top of the strip**, before the fader and before every send, so what you shape is what the strip
sends as well as what it plays. The **rack's EQ is at the end of the console** — after every return, before the master fader —
so it shapes the rooms and the echoes too. That is what makes it the master's tone rather than a fifth strip's.

### Why the gains are gentle

A gain knob that jumped would click: a filter whose coefficients step is a discontinuity, and on a shelf it is audible however
fast the blocks are. So a band's gain **slides** to whatever the knob says, and a sweep sounds like a control being turned.
Drag `LOW` from the middle to the top and listen to the bottom of the mix arrive rather than jump.

## The delay

A dub delay: an echo you send to, one per strip and one for the rack.

![The delay column: TIME, FDBK and TONE for the track and for the rack, with SYNC and PING under each heading](img/delay-column.png)

| Knob | What it does |
|---|---|
| `TIME` | how far apart the repeats are |
| `FDBK` | how many of them there are |
| `TONE` | how dark each pass comes back |
| `FREE` | whether `TIME` is a free time rather than a division of the tempo |
| `PING` | whether the repeats alternate between the two sides |
| `ON` | whether the delay runs at all |

`TIME` is normally a **division of the tempo** — `1/16`, `1/8T`, `1/8`, `1/8.`, `1/4`, `1/4.`, `1/2` — so the echo stays with the
music when you change the tempo. The knob steps from one division to the next; drag it and it clicks onto each in turn.
**`FREE`** swaps that for a time in milliseconds, and the knob keeps the position it was in, so turning `FREE` on and off does
not lose your place. The key is the mode it is in: it reads `SYNC` while `TIME` is a division of the tempo and `FREE` once it
is a free time.

A tempo change or a division turn **bends** the tail rather than clicking: the line's read pointer slides to its new length
instead of jumping. The echo wobbles for a moment while it moves, which is what a tape delay does when you change its speed.

`FDBK` stops short of running away. Every repeat is quieter than the one before it, at every setting, and a delay always
decays — loud, but it decays. (A delay that can settle into a howl of its own is a round of its own, recorded where the
project keeps its ideas.)

`TONE` is a filter **inside the loop**, so each pass comes back darker than the last and the repeats sink away instead of
piling up. There is a fixed high-pass as well, so the echo never muddies the bass.

**`PING`** throws the repeats across the image: the first comes back on one side and the next on the other.

### Where a delay send is taken

Both delay sends — `DLY` on the strip and `GDL` into the rack's — are taken at **the strip's `PRE`/`POST` pair**, the same one
the reverbs' sends are taken at. `PRE` is the throw: the echoes are fed from the strip before its fader, so you can pull the
dry down — or hold it silent — and the repeats still arrive. `POST` is the ordinary send: the echo follows the fader down and
goes with it.

Either way the **mute takes it away**. A muted strip is a strip nobody hears, and it feeds nothing.

A DAW would give each of the four sends its own switch, which is the honest shape; this strip has 34 pixels for four knobs, so
one pair decides all four, and the wishlist carries the per-send version for the round that gives an effect its own slot.

### `ON` off fades

Switching a delay off **fades its return over a moment** and then clears the line. A repeat is a discrete event, so cutting
one is the one click a delay can make; the fade is too short to hear as a fade and long enough not to click. Off still means
silence within a blink, and switching it back on cannot replay the tail it was holding.

(A reverb is different: its `ON` off stops it at once. A tail that is diffuse enough to be a room is diffuse enough to be cut.)

## Where the effects sit

```
machine ─► EQ ─┬─► mute ─┬──────────────► every send, when the pair says PRE
               │         │                 (VERB, GLB, DLY, GDL)
               │         ├─► meter (post-mute, pre-pan)
               │         └─► fader ─┬────► every send, when it says POST
               │                    └────► dry × pan
```

and at the master:

```
every strip's dry ─┐
track returns ─────┼─► master sum ─► EQ ─► master fader ─► linked limiter ─► out
rack returns ──────┤
dying tails ───────┘
```

A rack effect does not feed another: the rack's reverb's tail is not sent to the rack's delay, and neither is fed to itself.
The returns meet at the master and nowhere else.

## Eco

Two seconds of delay line instead of three and a fifth is a **settings switch**, not a control in the mix: **`ECO`** in the
settings card ([`13-settings`](13-settings.md)). It saves about four megabytes across the rack, and because a two-second line
cannot hold the longest divisions at the slowest tempo, the synced `TIME` knob simply offers fewer of them. No detent promises
a repeat the line cannot play.

Toggling it reopens the audio stream — a moment of silence, once, when you ask for it — because the lines are cut to length when
the console is built and are never resized while it plays.

## What is saved

Every position on the band travels with the song and with a rack file: each strip's EQ (four) and its delay (six, and its two
sends), and the rack's own EQ and delay. `ECO` travels with the session too, beside `TOOLTIPS` and `AUTOSAVE`, because it is a
choice about the machine and not about the mix.

A song written before this round opens with every band flat, both delays off and both new sends shut: the sound it had.

## Elsewhere

- **The strips, the sends and the master** ([`24-the-mixer`](24-the-mixer.md)).
- **`ECO`, `TOOLTIPS` and `AUTOSAVE`** ([`13-settings`](13-settings.md)).
- **Every control on this face explains itself on hover**, and every word in [`20-reference`](20-reference.md).
