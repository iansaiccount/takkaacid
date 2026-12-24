# The vocoder

![The vocoder on a track slot: the SOURCE key reading DEVICE beside the MOD door, and the three dials MIX, SHIFT and RELEASE](img/vocoder-face.png)

`VOCODER` is the thirteenth kind a slot can hold: an effect that shapes a **carrier** — the sound of the device the slot sits
on — with a second signal, its **modulator**. Both signals pass through the same bank of sixteen band-pass filters, the
modulator's bands drive the carrier's bands through envelope followers, and a held chord comes out with the modulator's
spectrum: a voice, a drum loop, or the carrier itself makes it talk.

It is an **insert** effect, like `PUMP`: a vocoded signal *is* the carrier, not a copy beside it, so a track slot has no
`SEND`/`INSERT` toggle. The heading reads `TRACK VOCODER` with `ACID 1 (INSERT)` under it, the picker row reads
`VOCODER (INS)` once it is the slot's kind, and the slot's own send knob (`TRK1` or `TRK2`) is the insert's wet/dry mix as
it is for every inserted slot ([`25-the-effects`](25-the-effects.md)); `MIX` is the vocoder's own blend of the dry carrier
inside it. A `GLOBAL` slot has no channel to insert into, so a rack vocoder is a send return whose send knob is the level
it comes back at.

## The face

Three knobs, two keys and `ON`:

| Control | What it does |
|---|---|
| `SOURCE` key | which modulator the vocoder listens to: `DEVICE` or `SAMPLE`; each press cycles between them and the key prints the current source in its own word. `DEVICE` with no track picked is `SELF`, picked from the sidechain card's device list |
| `MIX` | the blend inside the vocoder: `0%` is the dry carrier through, `100%` the vocoded carrier alone, `75%` at launch |
| `SHIFT` | moves the analysis bands up or down by up to an octave, centred at no shift |
| `RELEASE` | the envelope follower's smoothing time, log-spaced from about `5` ms at the left to `200` ms at the right: left tracks tightly so consonants articulate, right smooths into legato |
| `MOD` | the current source's door: `SAMPLE` opens a file dialog, `DEVICE` opens the sidechain card where `SELF` is the first row; the door is dark until the source has something behind it |
| `ON` | whether the vocoder runs at all; off is a bypass, not silence |

`SOURCE` is a **key**, not a dial: it sits beside the `MOD` door, and a press cycles `DEVICE ↔ SAMPLE`. A fresh vocoder
launches at `SOURCE` = `DEVICE` with no track picked — `SELF`, the vocoder listening to its own sound — `MIX` 75%, `SHIFT`
centred and `RELEASE` at about 22 ms, so it is a vocoder with nothing to load and no track to choose.

`SHIFT` retunes only the **analysis** bank — the modulator's sixteen bands — and not the carrier's synthesis bank, so a
modulator's formants sit higher or lower on the carrier.

## The modulators

`MOD` is a **door and a light**, the compressor's `SC` idiom: it is lit while the current source has something behind it,
and a click opens what that source needs. `SOURCE` decides which door it is.

### `DEVICE`

`SOURCE=DEVICE` makes `MOD` open the compressor's own `SIDECHAIN` card: `SELF` and every other track by name, and a row
keys the vocoder by that track ([`25-the-effects`](25-the-effects.md)). `SELF` — the card's first row, and what a fresh
slot has, with `MOD` dark — is the vocoder listening to its **own sound**: the carrier is both modulator and carrier, and
it needs nothing loaded. The carrier is shaped against its own spectrum.

It is the same key the compressor reads — the same `sidechain` and `key_pre` bytes, the same `PRE`/`POST` tap, and the
same fall back to `SELF` when the keyed track is removed — so a keyed compressor and a keyed vocoder cannot disagree
about which track they listen to. The door is lit while a track is keyed. A key is one audio buffer old, as the
compressor's is.

**The key is taken before the source track's mute**, at both taps, so a muted source still modulates: a modulation source
does not have to be heard. `POST` follows the source's fader; `PRE` is before it, so a source faded down still modulates
on `PRE`.

### `SAMPLE`

`SOURCE=SAMPLE` makes `MOD` open a file dialog (`Choose a vocoder modulator`) for a file this build's decoder reads — a
WAV, an MP3, a FLAC, an OGG or an M4A. The chosen file is decoded, folded to mono — the modulator is analysed mono, as the
sampler folds its files and the compressor's key is a mono slice — and resampled to the engine's rate. It is copied into
the vocoder's sample store in the data directory beside a taken name, never overwriting, and the slot plays that copy.

**The whole sample loops**, from its first sample to its last and back to the top, always on while the slot is on; a new
file starts it from the top. There is no transport sync and no freeze.

The `MOD` door is lit while a file is loaded, and its tip reads `no sample loaded` while it is dark. A `SOURCE=SAMPLE` slot
with no file is a silent modulator, not an error: the dry half of `MIX` still passes, and a file that cannot be decoded
says why on the status line and loads nothing.

The sample is saved with the song or rack by **name** ([`25-the-effects`](25-the-effects.md)); a saved name whose file has
gone opens with a silent modulator and a notice naming it.

## Sixteen bands and the level

The bank is **16 log-spaced bands**, from 80 Hz to 8 kHz — a code constant, not a knob. Each band is a second-order
band-pass, and the modulator's band feeds a one-pole envelope follower. `SOURCE` picks which slice is analysed: the key
slice for `DEVICE` — the carrier's own input when no track is keyed, which is `SELF` — or the looped sample for `SAMPLE`.
`RELEASE` sets that follower's smoothing time — the same log-spaced `5`–`200` ms for every band — so a left dial follows
the modulator tightly and a right dial lets each band's level trail into the next.

Each band's envelope is compensated for its filter's noise bandwidth, and the set is normalised so the strongest band
passes at unity. That is the rule that keeps the carrier from being swallowed: the vocoded sum holds the carrier's own
level instead of losing it in sixteen band-passes, so a tone modulator passes the carrier's band at carrier level and a
broadband modulator keeps the bank's own gain. `MIX` then blends the untouched carrier back in: `0%` is the carrier
through, `100%` the vocoded carrier alone.

`ON` off is a **bypass**: the engine writes exact silence and forgets its filters and envelopes, and the strip passes its
own dry sound at unity.

## Learning and saving

The `SOURCE` key drives the slot's first knob, so it and the three dials are learnable through the slot's existing
effect-knob targets — `KNOB 1`, `KNOB 2`, `KNOB 3` and `KNOB 4` on a `TRACK FX` or `GLOBAL FX` row (`SOURCE`, `MIX`,
`SHIFT` and `RELEASE`). The shipped templates map the first three knob slots (`SOURCE`, `MIX` and `SHIFT`), so `RELEASE`
is teachable by hand rather than in the default template; no new template row is needed. `MOD` is a door, not a learnable
control, like `SC`.

Save version 43 records each slot's vocoder sample name beside its other fields; a version-42 document opens with no
sample on any slot.
