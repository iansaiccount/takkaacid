# The effects

![The effects band: three columns — two slots and the EQ — each with the track's row over the rack's](img/mixer.png)

Under the channel strips is the **effects band**, and it is three columns wide. The first two are **slots**; the third is the
strip's **`EQ`**. Each column has two rows — the **selected track's**, over the **rack's** — so four slot instances and both EQs
are visible at once, and nothing is hidden except a paged kind's later pages.

A slot is a **place**, not an effect: it holds one of fifteen kinds, and you choose which. That is what keeps the band the same size
whatever you pick — every kind is three knobs at a time and an `ON`, and at most three keys, with a `1/2` page key on the
three kinds that show more than three controls over two pages (`AMP`'s six, the compressor's `MAKEUP` on page 2, and the
vocoder's `RES` and `ATTACK`; a page view, not a setting) and a `1/3` page key on `MUTATOR`, whose nine knobs span three
pages (`1/3`, `2/3`, `3/3`) — so choosing a different effect redraws the captions rather than
moving the console.

The band is the console's, so this page assumes the strips above it ([`24-the-mixer`](24-the-mixer.md)): a track row is the strip
the strip band lights, and a global row is the rack's own instance.

## Choosing what a slot holds

**The heading is the door.** A click on it — `TRACK CHORUS`, `GLOBAL DELAY`, whatever that row is — opens the **picker** for that
row: a card over the band with one row per kind and the slot's current kind lit. Picking a row makes that slot that kind and closes
the card; `CLOSE`, `Escape` and a click outside the card put it away without changing anything.

![The effect picker: the kinds a slot can hold, with the one it holds now lit](img/effect-picker.png)

**The knobs stay where you are.** A kind change writes the kind and nothing else: the positions and the two keys are exactly
where the previous kind left them. Switch a slot from `CHORUS` to `PHASER` and back and you get the positions you left, both times
— which, for a kind whose captions are different, means the *positions*, not the old meaning. The exceptions are `PUMP`, `AMP`, `ROBOT`
and `MUTATOR`: picking `PUMP` brings its three knobs to its own launch positions — on the downbeat with unity makeup — so a fresh
pick is the classic duck at once, picking `AMP` brings all six of its knobs to their launch so a fresh pick sounds like an amp
rather than a silent slot, picking `ROBOT` brings `SOURCE`, `MIX` and `SHIFT` to its launch — `DEVICE` with no key, 90% wet,
centred — so a fresh pick is the classic robot voice at once, and picking `MUTATOR` brings all nine of its knobs to their launch
with `ENV` mode, the destination on `VCF` and page 1; after that, those kinds' knobs behave like every other kind's.

**A kind change cuts the tail.** What a slot was holding is emptied when its kind changes, so a delay that was ringing stops on the
block the picker closes. That is the one deliberate cut this console makes, and it is what stops a ghost: switching back finds the
knobs where you left them and the line empty.

**A routing change does not.** Moving a slot between `SEND` and `INSERT` is the same effect changing *place*: its engine keeps
everything it was holding, and its sound crosses from the return to the channel over a few milliseconds. A ringing throw flipped
into the channel comes back at the insert's mix rather than being cut, and nothing clicks.

Hovering a heading explains the door and names the kind that row holds; hovering a knob explains what that kind's knobs do.

## The fifteen kinds

| Kind | What it is | Its knobs | Under the heading |
|---|---|---|---|
| `REVERB` | a room | `SIZE`, `DAMP`, `PRE-DLY` | — |
| `DELAY` | an echo that follows the tempo | `TIME`, `FDBK`, `TONE` | `FREE`/`SYNC`, `PING` |
| `CHORUS` | a short modulated delay: one machine made to sound like two | `RATE`, `DEPTH`, `TONE` | — |
| `SHAPER` | a wave-shaper: parallel dirt under the dry when sent, the channel itself when inserted | `DRIVE`, `TONE`, `BIAS` | — |
| `PHASER` | four swept notches: the chorus's swooshing counterpart | `RATE`, `DEPTH`, `FDBK` | — |
| `CRUSH` | a defect by design: fewer bits and a slower sample rate | `BITS`, `RATE`, `TONE` | — |
| `COMPRESSOR` | a level controller that can listen to another track | `THRESH`, `RATIO`, `RELEASE` · `MAKEUP` over two pages | `FAST`/`SLOW`, `SC`, `1/2` |
| `PUMP` | a beat-synced compressor with a virtual metronome kick inside | `INTENSITY`, `OFFSET`, `MAKEUP` | — |
| `MIDI DELAY` | a tempo-synced echo of the notes themselves | `TIME`, `FDBK`, `GATE` | — |
| `CHORD` | one note becomes a chord | `TYPE`, `SPREAD`, `STRUM` | `UP`/`DOWN` |
| `ARPEGGIATOR` | held notes become a repeating figure | `RATE`, `GATE`, `OCTAVES` | `UP`/`DOWN`, `HOLD` |
| `AMP` | a guitar amp: drive → tone → cab, the first composite effect | `GAIN`, `BASS`, `MID` · `TREBLE`, `PRESENCE`, `MASTER` over two pages | `1/2` |
| `VOCODER` | sixteen bands shaping a carrier with a modulator: the synth that talks | `MIX`, `SHIFT`, `RELEASE` · `RES`, `ATTACK` over two pages | `SOURCE`, `MOD`, `1/2` |
| `ROBOT` | the simplified 70s robot-voice vocoder: sixteen bands with the tuning fixed | `SOURCE`, `MIX`, `SHIFT` | `MOD` |
| `MUTATOR` | a stereo pair of resonant low-pass filters with an envelope follower, a 4-waveform LFO and a VCA | `CUTOFF`, `RESO`, `ENV SWP` · `SENS`, `ATTACK`, `RELEASE` · `RATE`, `LFO DEP`, `WAVE` over three pages | `ENV`/`GATE`, `VCF`/`BOTH`/`VCA`, `1/3` |

Every kind is **wet**: there is no dry signal inside the effect to blend it against, so the mix is made outside it. Where that
happens is the slot's **routing** — `SEND`, beside the channel, or `INSERT`, in it — and [`SEND` and `INSERT`](#send-and-insert)
below is the page for it.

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
the left's. One machine sounds like two, and the strip's mono send comes back wide. Inserted instead of sent, the two sides are
folded to one — the strip is mono until its pan — so the width is a send's.

| Knob | What it does |
|---|---|
| `RATE` | how fast the sweep drifts, 0.05 to 8 Hz — the same knob the phaser has |
| `DEPTH` | how far the tap swings either side of its centre, up to ±10 ms |
| `TONE` | a filter on what comes back, to take the fizz off the shimmer |

`DEPTH` at zero is a fixed very short delay — a comb rather than a chorus — so the knob is the movement itself. The two sides
differ by up to a quarter cycle of the sweep, which is the width; there is no separate width control because there is nothing else
to decide.

A chorus has no feedback and no tail: switching it off is silence at once, not a fade.

### `SHAPER`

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

### `COMPRESSOR`

A level controller, and the one kind whose detector can listen somewhere else: it turns the slot down when **another track** is loud,
which is what makes a bass duck under a kick without anyone riding a fader.

![The compressor on page 1: THRESH, RATIO and RELEASE, with the 1/2 page key beside SLOW and SC](img/compressor-face.png)

![The compressor on page 2: MAKEUP alone, with the 1/2 key lit](img/compressor-face-page2.png)

| Knob | What it does |
|---|---|
| `THRESH` | where it starts: 0 dB at the left, which nothing reaches, down to -48 dB at the right, which everything does |
| `RATIO` | how far it leans once it is over: 1:1 is nothing at all, 20:1 is nearly a limiter |
| `RELEASE` | how long it takes to let go, from 30 ms — a grip — to a second, a slow breath |
| `MAKEUP` | the output gain after the curve, alone on page 2: unity at the left, +24 dB at the right |
| `FAST` | the attack: `FAST` catches a transient in 5 ms, `SLOW` in 35 and lets the front of a note through |
| `SC` | which track the detector hears. `SELF` (the key dark) is the slot's own sound; lit is another track |
| `1/2` | which page of knobs is up: page 1 is `THRESH` `RATIO` `RELEASE`, page 2 is `MAKEUP` |
| `ON` | whether it works at all |

`MAKEUP` sits on a **second page**, reached by the `1/2` key under the heading: page 1 is the three compression knobs and
page 2 is `MAKEUP` alone. Like the amp's page key it is a view, not a saved setting, and `FAST`, `SC` and `ON` stay in
place on both pages. At the left it is unity, so a fresh compressor adds nothing; turned up it brings the compressed signal
back up without moving the fader. In `SEND` the slot's send knob is how much of the compressed sound you want back, and in
`INSERT` it is the wet/dry mix, so `MAKEUP` is there when you want it rather than the only way to make up the level.

The contrast is a ratio and not a colour: a `RATIO` of 1:1 and a `THRESH` at the left are both "not working", so the knobs read as
numbers rather than as a taste.

Switch `ON` off and it is a **bypass**: the engine clears, and the slot is itself at once, with no gain step left behind — a
compressor's gain is a state, so the engine's `clear` zeroes it rather than letting the last few decibels of reduction ring on.

### The key: `SC`

The second key is a **door and a light**. A click opens a `SIDECHAIN` card listing **`SELF`** and every other track by name; a row is
the answer — the slot is keyed by that track, the card closes, and the key's tip names it: `Keyed from ACID 2.`, or `Keyed from
ACID 2, pre-fader.` once the tap is `PRE`.

![The sidechain card: SELF and the other tracks, with the one the slot listens to lit](img/sidechain-card.png)

`SELF` is the key **dark**, and it is what a fresh compressor has: the slot listens to its own input, which is an ordinary
compressor. A track that is keyed by another is the other thing — its own sound decides nothing, and it goes quiet when the key
plays. That is a ducker, and it is the point of the card.

**Where the key is taken is yours to choose.** The card's bottom row carries `PRE` and `POST` beside `CLOSE` — one switch drawn twice,
the idiom the strip's own send pair uses — and the lit half is what the slot listens at:

| The pair | The detector hears |
|---|---|
| `POST` lit, the default | the key track **after its fader** and before its mute, before its pan: the fader is the key's level, so pulling it down lets the duck go |
| `PRE` lit | the key track **before its fader** and before its mute, before its pan: the pump stays with the source's fader down |

A click writes the tap and **leaves the card open**, because a tap is a mode rather than the answer a row gives. `PRE` is how a kick keeps
ducking the bass while the kick itself sits low in the mix. **The key is taken before the mute**, at both taps: a muted source still modulates
— a modulation source does not have to be heard, and muting the key track changes neither tap.

The strip's own `PRE`/`POST` pair is the **sends'** (below, [the four sends](#the-four-sends)); the key's tap is this card's, and the two
never move each other — a strip sending `PRE` can still be keyed `POST`, and the other way round.

**A key is one audio buffer old** — around ten milliseconds at the size the app asks for — so the duck lands just behind the transient that
caused it rather than on it, and the `FAST` attack closes the rest of the gap.

Only the **compressor** and the vocoder's and robot's `DEVICE` source read a key. Every other kind has the same two key slots — a slot is the same shape whatever it holds — but
their second key is nothing, so a kind change keeps the source and stops using it: pick `REVERB` in a keyed slot and it sounds like
a `REVERB`; pick `COMPRESSOR` back and the track is still the key, exactly as the knobs come back. A `VOCODER` or `ROBOT` slot's second
key is its `MOD` door, which wears the same light and opens the same card while `SOURCE` is `DEVICE`
([`33-the-vocoder`](33-the-vocoder.md), [`34-the-robot-voice`](34-the-robot-voice.md)).

**A key is a track, not a position.** The source is stored by the track's **device number**, which never moves when a machine is
dragged or removed-and-readded, so a reorder leaves the ducker listening to the same machine. When the track that keyed it is
**removed**, the slot falls back to `SELF` — in the session at once and in the next save — because a hidden setting pointing at a
machine that is gone would be a compressor that ducked to nothing. The key is a light, and it goes out with the track.

A `GLOBAL` slot can be keyed too, and its list is every track: the rack has no track of its own to leave out. The rack's own slots
are fed by every strip's global send, so a rack compressor keyed by the kick ducks the whole console's send.

A compressor works **either way**: `SEND` puts the compressed sound beside the channel and the knob decides how much comes back;
`INSERT` puts it in the channel and the knob is the wet/dry mix. A keyed insert is a ducked strip — the usual way to build the
pumping bass.

### `PUMP`

The manual compressor's pumping job made easy: a virtual metronome kick inside the effect, so one knob gives the classic house
duck without routing a track into `SC`. `PUMP` sits after `COMPRESSOR` in the picker, with the three MIDI effects at the end of
the list. `PUMP` is a **channel effect**: on a track it always sits in the channel — the heading reads `ACID 1 (INSERT)` and
the track row has no `SEND`/`INSERT` toggle under its `ON` key — because a parallel copy beside the dry cannot duck the dry. Its `TRK` knob is the
wet/dry mix; leave it at 1 for the strip to be the pump alone. A `GLOBAL` rack slot has no channel, so a rack pump stays a wet
send return.

| Knob | What it does |
|---|---|
| `INTENSITY` | how deep the duck is: a wire at the left, two percent gain at the trough — about -34 dB — at the right |
| `OFFSET` | where the duck lands: `0` is the downbeat (the default), `0.5` the half beat, `1` the end of the beat |
| `MAKEUP` | gain after the pump: -12 dB at the left, unity at the centre, +12 dB at the right |
| `ON` | whether the pump runs at all |

The duck is a kick-keyed sidechain shape, not a symmetrical wobble: just after the duck point the gain drops over a short attack
(about 7.5 ms at 120 BPM), then releases across the rest of the beat back to unity by the next beat. At the launch positions
(`INTENSITY` 65%, `OFFSET` 0, `MAKEUP` unity) that is the classic house and techno pump.

Unlike the compressor's `MAKEUP` on a second page, `PUMP` carries `MAKEUP` as its third knob because its three knobs are the whole
control: there is no `SC` key and no manual threshold. One beat is a quarter note at the rack's tempo; every pump instance on the console,
track or rack, shares the same phase, and a transport start resets that phase to the downbeat so the duck lands on the beat rather
than wherever the clock happened to be. `ON` off is a bypass, like every other kind.

### `AMP`

A guitar amp — **drive → tone → cab** — and the first **composite** effect: three stages chained where every other kind is one.
`GAIN` drives a soft clip, the three-band tone shapes it, and a speaker emulation colours it back. It is also the first two-page
kind (the compressor's page-2 `MAKEUP` and the vocoder's `RES` and `ATTACK` are the other two): six knobs over two pages, three at a time, reached by the `1/2` key
under the heading.

![The amp on page 1: GAIN, BASS and MID, with the 1/2 page key under the heading](img/amp-face.png)

![The amp on page 2: TREBLE, PRESENCE and MASTER](img/amp-face-page2.png)

| Knob | What it does |
|---|---|
| `GAIN` | gain into the soft clip: clean at the left, a wall further up |
| `BASS` | the low shelf of the three-band tone, cornered at 120 Hz |
| `MID` | the bell of the three-band tone, at 1 kHz |
| `TREBLE` | the high shelf of the three-band tone, cornered at 6 kHz |
| `PRESENCE` | the speaker's top shelf: how bright the cabinet is |
| `MASTER` | the output level of the whole amp |
| `1/2` | which page of knobs is up: page 1 is `GAIN` `BASS` `MID`, page 2 is `TREBLE` `PRESENCE` `MASTER` |

The `1/2` key is a **view, not a setting**: it flips which three of the six knobs the cells show, it is never saved or learnable,
and it returns to page 1 when the kind changes. `AMP` is an audio effect, so it is routable — `SEND` beside the channel or
`INSERT` in it, like the other audio kinds — and its `ON` key is the bypass.

### `VOCODER`

Sixteen log-spaced bands, 80 Hz to 8 kHz, shape a carrier — the device the slot sits on — by a modulator: another track's
key (`DEVICE`, whose `SELF` row listens to the carrier's own sound and is the default) or a looped sample (`SAMPLE`). It is
an **insert** effect like `PUMP`, because a vocoded signal is the carrier and not a copy beside it. `SOURCE` cycles the
modulator between `DEVICE` and `SAMPLE`, `MIX` blends the dry carrier back in, `SHIFT` moves the analysis bands up or
down, `RELEASE` sets the envelope follower's release, and the `MOD` door opens the sample browser for `SAMPLE` and the
sidechain card for `DEVICE`. `RES` (the band-pass sharpness) and `ATTACK` (the follower's rise) sit on **page 2**,
reached by the `1/2` key beside `SOURCE` and `MOD`. The page is [`33-the-vocoder`](33-the-vocoder.md).

### `ROBOT`

The simplified 1970s robot-voice version of the vocoder: the same 16 log-spaced bands with the tuning fixed — a faster
envelope attack and release and a sharper band Q — and a one-page face of `SOURCE`, `MIX` and `SHIFT` beside the `MOD` door. It
is an **insert** effect like `PUMP` and `VOCODER`, with no `SEND`/`INSERT` toggle; a fresh pick lands on its launch positions,
and it shares the vocoder's sample store and saved sample name without a save-version change. The page is
[`34-the-robot-voice`](34-the-robot-voice.md).

### `MUTATOR`

A stereo pair of 24 dB/oct resonant low-pass filters with an envelope follower, a 4-waveform LFO and a VCA: the
Mutronics Mutator's squelch, gated filtering and stereo sweeps. Its nine knobs span **three pages**, reached by the `1/3` page
key under the heading (`1/3`, `2/3`, `3/3`, wrapping): `CUTOFF`, `RESO` and the bipolar `ENV SWP` on page 1; `SENS`, `ATTACK`
and `RELEASE` on page 2; `RATE`, `LFO DEP` and the four-step `WAVE` detent (`TRI`, `SQR`, `RAMP+`, `RAMP-`) on page 3. The
first key is `ENV`/`GATE`, the second cycles the LFO destination `VCF` → `BOTH` → `VCA`, and `ON` and the track row's
`SEND`/`INSERT` routing toggle are the shared controls. A fresh pick resets it to its launch positions. It is wet only and
routable, the follower reads only its own input, the VCA is always in and the right side's LFO is always inverted. The page is
[`41-the-mutator`](41-the-mutator.md).

## MIDI effects

Three kinds in the same catalogue are **MIDI effects**: they rewrite the notes a track plays before its voices hear them,
not its sound. MIDI effects live in track slots only, on pitched tracks — `ACID`, `SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY` and `CORGY`; `GLOBAL`
rows and `DRUMS` track rows offer audio kinds only. A slot's `ON` key is its bypass: off passes notes straight through, and
switching it off, changing the kind, or stopping or pausing releases the notes it scheduled and clears pending repeats and
latches. With no active MIDI effect the note path is untouched.

**What they hear and what they never write.** A MIDI effect sees the track's pattern steps and live notes from MIDI and the
computer keyboard, with their velocity and accent. Step entry and recording write the dry note you played: generated chord,
arpeggio and delay notes are audition only and never enter the pattern or the saved bank. While an active MIDI effect is in
the path, a pattern step is one grid cell long and its `SLIDE` flag is ignored; with no active MIDI effect the slide and
length behaviour is unchanged.

**Stopping or pausing flushes** scheduled MIDI notes and clears `HOLD`; while paused, MIDI-effect ticking and live input are
suspended until resume (keys still physically held seed a fresh arpeggio phase), while stopped keys still audition through
the effect. A muted track keeps its MIDI effects running, so unmuting rejoins in time.

A MIDI slot has no audio send: its `TRK1`/`TRK2` knob is inert and says so in its tip, while an audio effect in the other
slot keeps its send and routing. Two MIDI slots chain in slot order, before the voices.

### `MIDI DELAY`

Three knobs and no spare keys: `TIME` is a division of the tempo (default `1/8`), `FDBK` how many repeats and `GATE` each
repeat's length as a proportion of `TIME`.

Each incoming note passes through dry at its original timing and schedules echoes at multiples of `TIME`, each quieter than
the last according to `FDBK`; an accent survives only while the repeat stays above the accent threshold. An echo's length is
fixed when the note starts at `GATE × TIME`, independent of how long the input note lasts, so a held live note can echo
before its release is known; an input note-off releases only the dry note and never cancels scheduled echoes. `FDBK` at zero
schedules no echoes. Bypass, a kind change, stop and pause clear every pending repeat.

### `CHORD`

Three knobs and one `UP`/`DOWN` switch (default `UP`, the strum's direction): `TYPE` picks one of six shapes, `SPREAD` how
open they sit, and `STRUM` adds 0 to 100 ms between successive note starts.

| `TYPE` | intervals above the root |
|---|---|
| `5TH` | 0, 7 |
| `MAJ` | 0, 4, 7 |
| `MIN` | 0, 3, 7 |
| `SUS` | 0, 5, 7 |
| `7TH` | 0, 4, 7, 10 |
| `MIN7` | 0, 3, 7, 10 |

`SPREAD` is `CLOSE` (the intervals as listed), `OPEN` (the highest chord tone an octave up) or `WIDE` (every tone above the
root an octave up; for the two-note `5TH`, `OPEN` and `WIDE` are the same). Each incoming note emits the root plus the
type's intervals, clamped to MIDI 0..127 with duplicate pitches dropped, copying the input velocity and accent. A note-off
releases every generated note at once, even one whose strummed start is still pending. On a mono 303 the chord is still a
stream of notes (last-note priority sounds one at a time); with an `ARPEGGIATOR` after it, the arpeggiator takes the chord as
its held set.

### `ARPEGGIATOR`

Three knobs and two switches: `RATE` is a division of the tempo (default `1/16`), `GATE` note length as a proportion of
`RATE` (about half at launch), `OCTAVES` one to four (default one); the switches are `UP`/`DOWN` order (default `UP`) and
`HOLD` (default off).

The arpeggiator replaces its input notes: held notes feed its held set and are not passed dry, and it emits its own tick notes
and note-offs. The first tick fires on the same sample the held set goes from empty to non-empty; the tick clock then runs
free at `RATE` even while the transport is stopped, and adding or removing notes while it is non-empty never resets its phase.
It re-anchors on the next empty-to-non-empty transition, a bypass or kind change, stop or pause, or a `HOLD` clear. With
`OCTAVES = N`, the order is ascending by octave then sorted note; `DOWN` plays that whole list in reverse (starting at the
highest octave, not repeating at each octave). Each note lasts `GATE × RATE`, clamped to end before the next tick; with no
input and `HOLD` off it emits nothing, and a single held note repeats as a rhythmic note generator. `HOLD` latches the current
set after the keys release and replaces it on the next new note; it clears on bypass, kind change, stop or pause.

## `SEND` and `INSERT`

A slot has a **routing** as well as a kind: where its sound goes. On a track slot whose kind can be either, the routing is the
**toggle directly under the `ON` key**: it reads **`SEND`** (the default, dark) or **`INSERT`** (lit), and a click flips it
without opening the picker card. When that toggle is present the `ON` key moves up and is a little smaller to make room for it;
global rows, MIDI kinds, `PUMP`, `VOCODER` and `ROBOT` have no toggle and keep the single centred `ON`. An inserted slot's name in the picker row
prints **`(INS)`** after the effect name (`CHORUS (INS)`), and the band heading's second line prints **`ACID 1 (INSERT)`** under
the track's effect name.

| Routing | Where the slot sits | What its knob is |
|---|---|---|
| `SEND` | beside the channel: fed by the strip's send, returned at the master | how much of the strip goes into a fully wet effect |
| `INSERT` | **in** the channel, after the strip's `EQ` and before its `MUTE` | the effect's **wet/dry mix**: left is the dry, right is the effect alone |

`SEND` is what every slot was before this existed, and it is what a song written on an older build opens with. It is what you want
for a room or an echo: the effect sits beside the channel, the dry stays the loudest thing, and a fader move leaves the effect
where it is.

`INSERT` is what you want for **dirt and character** — a `SHAPER`, a `CRUSH`, a `CHORUS` — because the effect *replaces* the sound
rather than sitting under it. It is in the channel, so:

- the fader **rides the processed sound**: at a mix of 1 the strip *is* the effect, and a fader at zero is **silence**. That is the
  opposite of a `PRE` send, which is the one that still sounds with the fader down;
- the **mute** takes it, and the strip's **meter** reads it;
- the strip's `PRE`/`POST` **tap** sees it, so a send taken from that strip — its own, or the rack's — carries the inserted sound;
- the engine is fed **before** the fader, so pulling the fader down does not stop a delay filling: the tail is there when the
  fader comes back.

**Two inserts are a chain.** Slots run left to right, slot 1 then slot 2, so a drive in the first and a crush in the second is not
the same sound as the other way round — the signal order is the band's order, as printed.

### `ON` off is a bypass, not silence

On an inserted slot, `ON` off means **the strip without that effect**: no engine runs and the dry passes at unity. It is never
silence at a mix of 1 — a mix of 1 with `ON` off would be a strip that a key silently muted, which is the one thing an `ON` key
must not do. A mix of **0** is the same bypass: the strip is itself.

An `ON` slot whose engine has nothing to say yet — a delay between repeats, a room whose tail has died — contributes silence and
the dry is still scaled by `1 - mix`. That is what a wet/dry mix *is*; the engine's silence is not the knob's business.

### The return is folded to mono

An inserted effect's stereo return is **folded to one channel** (`l == r`): a `CHORUS` or `PHASER` inserted is not wide. The
console's strips are mono until their pans, and a stereo channel would re-argue the mute, the meter, the pan, the tap and all four
sends — so the fold came first, and a stereo strip was weighed and **dropped**: the strips stay mono until their pans. What you
kinds are usually better **sent**: as a send their return is stereo, and the width is the point.

### The rack's two slots only ever send

A `GLOBAL` row has **no routing toggle**. The rack's two slots are fed by every strip's global send and sit at the master;
there is no one channel for them to be inserted into. A file that says otherwise is repaired on load. `TRK1` and `TRK2` are the
two that can insert, and their tips say so when their slot is.

### Changing the routing

A slot owns **one** engine, so a flip cannot be two paths at once: it is a **move**. The engine is fed the channel either way — at
`SEND` the tap, which is that same signal scaled by the mute (and, at `POST`, the fader); at `INSERT` the channel itself — so over a
few milliseconds the input's level and the output's destination slide **together**: the channel's share rises exactly as the
return's falls, and the same sound crosses from one place to the other. Nothing is cleared: a tail you were hearing carries on into
its new place, and there is no hole to fall into while a room's pre-delay or a chorus's lag arrives. A **kind** change still cuts,
as above.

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

Each strip has **four places to send it**, and each is a knob. Every kind is completely wet, so in `SEND` the knob is how much of
the strip goes into the effect — there is no dry/wet control to hunt for inside the effect, because the dry was never in it:

| Knob | Feeds |
|---|---|
| `TRK1` | the strip's **own** first slot: the `SLOT 1` column's track row. It belongs to that machine, and it dies with it |
| `GLB1` | the **one shared** first slot every strip sends into: the `SLOT 1` column's global row |
| `TRK2` | the strip's **own** second slot: the `SLOT 2` column's track row |
| `GLB2` | the **one shared** second slot: the `SLOT 2` column's global row |

A caption names a **slot**, never a kind: choosing a different effect never renames a send, and `TRK1` keeps meaning "this strip's
first slot" whether that slot is a room, a chorus or a crusher.

**When your slot is `INSERT`ed, its send knob changes reading.** `TRK1` is no longer "how much goes into the first slot": the slot
is in the channel, so the same knob is its **wet/dry mix** — left is the dry, right is the slot alone. `TRK2` reads the same way
for the second slot. `GLB1` and `GLB2` never change: the rack's slots cannot be inserted, so they are always sends. A knob whose
meaning moves says so in its tip.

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
everything, `PRE` or `POST`, of every send. A muted strip feeds nothing to its sends: either way, the **mute takes it away**.

**Muting a strip stops it feeding the slots it sends to; it does not empty them.** Its dry sound, all four of its sends and its
meter go, and the tail that is already in the room keeps ringing until it decays. An **inserted** slot is the exception and it is
the insert's own point: it sits in the channel before the mute, so a muted strip keeps filling it — silently, because the insert's
output is muted with the rest — and that is why its tail is still there when you unmute. If you want silence, `MUTE` is the
control. If you want a *sent* room to keep being fed while the machine goes quiet, leave the strip unmuted and pull its **fader**
down: with `PRE` lit the sends do not follow the fader.

## Where the effects sit

```
machine ─► EQ ─► [SLOT 1 if INSERT] ─► [SLOT 2 if INSERT] ─► mute ─┬─► meter (post-mute, pre-pan)
                                                                   ├─► every send, when the pair says PRE
                                                                   └─► fader ─┬─► every send, when it says POST
                                                                              └─► dry × pan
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

Every position on the band travels with the song and with a rack file: each of a machine's two slots (its kind, its **routing**,
its `ON`, its positions and its two keys) and its four sends, its `PRE`/`POST` and its EQ; and the rack's master, its two
slots (always `SEND`), its EQ and its shared sends' destinations. `ECO` travels with the session too, beside `TOOLTIPS` and
`AUTOSAVE`, because it is a choice about the machine and not about the mix.

A document that does not carry a slot's fields opens on the defaults: **slot 1 = `REVERB` and slot 2 = `DELAY`** at their
launch positions, every slot `SEND`, and every level at its default. A hand-edited or saved MIDI kind on a `GLOBAL` slot or a
`DRUMS` track slot is repaired to that slot's default audio kind. `SavedSlot` stores its kind as a catalogue index and its
vocoder `sample` name optionally ([`33-the-vocoder`](33-the-vocoder.md)); an absent name reads as no sample. A `ROBOT` slot
shares that sample name and store, so adding the kind changed no save version.

## Learning a control

Every effect knob, switch and `ON` is learnable on the explicit row you click — `TRACK FX 1/2`, `GLOBAL FX 1/2`, or
`TRACK EQ`/`GLOBAL EQ`. `KNOB 1..9` turn the slot's nine knobs, `SWITCH 1..2` toggle the two kind switches, and `ON` toggles the
row; an EQ row uses its three knobs (`KNOB 1..3`) and `ON` with no switch targets. A template or card row uses the focused layer resolved
through the band row in focus ([`14-midi`](14-midi.md), [`29-performance-templates`](29-performance-templates.md)).

## Elsewhere

- **The strips, the sends and the master** ([`24-the-mixer`](24-the-mixer.md)).
- **The MIDI effects and the save version** ([`25-the-effects`](25-the-effects.md)).
- **`ECO`, `TOOLTIPS` and `AUTOSAVE`** ([`13-settings`](13-settings.md)).
- **`Shift+Tab`**, the console's own key, is in the gesture table ([`20-reference`](20-reference.md)).
- **Every control on this face explains itself on hover**, and every word in [`20-reference`](20-reference.md).
