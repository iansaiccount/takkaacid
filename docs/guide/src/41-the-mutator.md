# The Mutator

![The Mutator on page 1 of a track slot: CUTOFF, RESO and ENV SWP, with the ENV key, the VCF destination key and the 1/3 page key](img/mutator-face.png)

![The Mutator on page 2: SENS, ATTACK and RELEASE, with the 2/3 page key lit](img/mutator-face-page2.png)

![The Mutator on page 3: RATE, LFO DEP and WAVE, with the 3/3 page key lit](img/mutator-face-page3.png)

`MUTATOR` is a recreation of the Behringer Mutator — itself a clone of the 1990s Mutronics Mutator: a **stereo pair of
24 dB/oct resonant low-pass filters**, an **envelope follower**, a **4-waveform LFO** and a **VCA**, mono in and
stereo out. Its signature sounds are the envelope squelch, gated filtering that snaps open and shut with the level,
and stereo sweeps and auto-panning from the right side's inverted LFO. It is the fifteenth kind a slot can hold,
appended after `ROBOT`.

It is **wet only**, like every kind: there is no dry signal inside it, so the mix is made outside it. It is
**routable** — `SEND` beside the channel, or `INSERT` in it — with the routing toggle under the track row's `ON`
key. Inserted, its stereo return is folded to one channel like every other inserted effect, so the width is a
send's; sent, the two sides come back wide.

## The three pages

Nine knobs over three pages of three, reached by the `1/3` page key under the heading — page 1 is `CUTOFF` `RESO`
`ENV SWP`, page 2 is `SENS` `ATTACK` `RELEASE`, and page 3 is `RATE` `LFO DEP` `WAVE`. The page key cycles
`1/3` → `2/3` → `3/3` → `1/3`; it is a **view, not a setting**, never saved or learnable, and it returns to page 1
when the kind changes.

| Knob | Page | What it does |
|---|---|---|
| `CUTOFF` | 1 | the base cutoff of both filters, 30 Hz at the left to 12 kHz at the right, logarithmically |
| `RESO` | 1 | the ladder's resonance, from flat at the left to just short of self-oscillation at the right |
| `ENV SWP` | 1 | how far the envelope follower sweeps the cutoff, bipolar: up to 4 octaves down at the left, zero at the centre, up to 4 octaves up at the right |
| `SENS` | 2 | the follower's input gain, 0.5 at the left to 64 at the right, logarithmically; it also sets how quiet an input opens the `GATE` |
| `ATTACK` | 2 | how fast the follower rises, 1 ms at the left to 2000 ms at the right, logarithmically |
| `RELEASE` | 2 | how fast the follower falls, 10 ms at the left to 5000 ms at the right, logarithmically |
| `RATE` | 3 | the free-running LFO's speed, 0.1 Hz at the left to 100 Hz at the right, logarithmically |
| `LFO DEP` | 3 | the LFO's depth: at full depth it moves the cutoff by up to 4 octaves and the VCA by its full swing; at zero it does nothing |
| `WAVE` | 3 | the LFO's shape, a four-step detent: `TRI`, `SQR`, `RAMP+`, `RAMP-` |

## The keys

| Key | What it does |
|---|---|
| `ENV` / `GATE` | whether the envelope follower follows the sound's level (`ENV`, dark at launch) or switches fully on when the input crosses the sensitivity threshold (`GATE`, lit), shaping both the filter sweep and the VCA |
| `VCF` / `BOTH` / `VCA` | where the LFO goes, always lit: a click cycles `VCF` → `BOTH` → `VCA` → `VCF`. `VCF` sweeps the filter cutoff, `VCA` swells the level for tremolo and stereo panning, and `BOTH` does both |
| `1/3` / `2/3` / `3/3` | which page of knobs is up; a view, not a saved setting |
| `ON` | whether the mutator runs at all; off is exact silence and clears both filters and the follower, so switching back on starts clean |
| `SEND` / `INSERT` | the track row's routing toggle under `ON`; there is one on a track slot and none on a `GLOBAL` row |

## The stereo pair, the follower and the LFO

Both channels run the same 24 dB/oct ladder filter over the same input. Each channel's cutoff is the base cutoff
swept up or down by the envelope follower (`ENV SWP` octaves) and, when the destination includes the filter, by the
LFO — up to **±4 octaves** at full depth. **The right side's LFO is always inverted**, so a mono send comes back
with opposite filter sweeps, and opposite levels when the LFO reaches the VCA: that is the auto-pan. The
**VCA is always in** — each channel's gain is the follower's level — and the LFO only adds its swell to that gain when the
destination is `VCA` or `BOTH`.

In `ENV` mode the follower rises and falls toward the input's level, multiplied by `SENS`; in `GATE` mode it
switches fully on while that scaled input is over the threshold and off below it. `ATTACK` shapes the rise and
`RELEASE` the fall in both modes. The LFO runs free from the moment the mutator starts, and its four waves read
`-1` to `+1`: `TRI` starts at zero rising, `SQR` is `+1` for the first half, `RAMP+` rises from `-1` to `+1` and
`RAMP-` falls from `+1` to `-1`.

There is **no external sidechain** this round: the follower reads only the mutator's own input, so there is no `SC`
or `MOD` door. The LFO is always linked and the right side always inverted, and the VCA is always in, so there are
no `LINK IN/OUT`, `LINK NORMAL/INVERT` or `VCA IN/OUT` switches to set.

## Launch and reset

A fresh `MUTATOR` pick resets all nine knobs to its launch positions — `CUTOFF` near 445 Hz, moderate `RESO`, +1.2
octaves of `ENV SWP`, `SENS` at the middle, a few milliseconds of `ATTACK` and about 25 ms of `RELEASE`, `RATE`
near 1.6 Hz, `LFO DEP` a quarter, `WAVE` on `TRI` — with `ENV` mode, the destination on `VCF` and page 1. After
that the knobs behave like every other kind's; changing kind away and back resets them again.

## Learning and saving

All nine knobs are learnable through the slot's existing effect-knob targets — `KNOB 1` through `KNOB 9` on a
`TRACK FX` or `GLOBAL FX` row — across the three pages, and the `ENV`/`GATE` key is `SWITCH 1`. The destination key
and the page key are views or selectors, not learnable controls, like `SC` and `MOD`. The shipped templates still
address only the first three knob slots (`KNOB 1`–`KNOB 3`), so `CUTOFF`, `RESO` and `ENV SWP` are on them and the
other six knobs are teachable by hand; no new template row is needed.

Save version **59** widened every slot from six knobs to nine and added a slot `mode` byte, which a mutator uses to
store its destination (`VCF`, `BOTH` or `VCA`). A document written before then opens with its six knob values kept,
the three new positions zeroed and the mode on `VCF`; the load stamps version 59. A mutator slot round-trips all
nine knobs, its `ENV`/`GATE` switch, its destination and its `ON`.

## Elsewhere

- **The effects band, the picker and routing** ([`25-the-effects`](25-the-effects.md)).
- **The mixer and the sends** ([`24-the-mixer`](24-the-mixer.md)).
- **Performance templates and effect knob targets** ([`29-performance-templates`](29-performance-templates.md)).
