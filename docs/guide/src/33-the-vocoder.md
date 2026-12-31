# The vocoder

![The vocoder on page 1 of a track slot: the SOURCE key reading DEVICE beside the MOD door, the dials MIX, SHIFT and RELEASE, and the 1/2 page key](img/vocoder-face.png)

`VOCODER` is the thirteenth kind a slot can hold: an effect that shapes a **carrier** — the sound of the device the slot sits
on — with a second signal, its **modulator**. Both signals pass through the same bank of sixteen band-pass filters, the
modulator's bands drive the carrier's bands through envelope followers, and a held chord comes out with the modulator's
spectrum: a voice, a drum loop, or the carrier itself makes it talk.

It is an **insert** effect, like `PUMP`: a vocoded signal *is* the carrier, not a copy beside it, so a track slot has no
`SEND`/`INSERT` toggle. The heading reads `TRACK VOCODER` with `ACID 1 (INSERT)` under it, the picker row reads
`VOCODER (INS)` once it is the slot's kind, and the slot's own send knob (`TRK1` or `TRK2`) is the insert's wet/dry mix as
it is for every inserted slot ([`25-the-effects`](25-the-effects.md)); `MIX` is the vocoder's own blend of the dry carrier
inside it. A `GLOBAL` slot has no channel to insert into, so a rack vocoder is a send return whose send knob is the level
it comes back at. For the simplified 1970s robot-voice version — one page, fixed tuning and a guided setup — see
[`34-the-robot-voice`](34-the-robot-voice.md).

![The vocoder on page 2: RES and ATTACK in the dial cells, with the 1/2 page key lit](img/vocoder-face-page2.png)

## The face

Five dials over two pages, the `SOURCE` key, the `MOD` door, the `1/2` page key and `ON`:

| Control | What it does |
|---|---|
| `SOURCE` key | which modulator the vocoder listens to: `DEVICE` or `SAMPLE`; each press cycles between them and the key prints the current source in its own word. `DEVICE` with no track picked is `SELF`, picked from the sidechain card's device list |
| `MIX` | the blend inside the vocoder: `0%` is the dry carrier through, `100%` the vocoded carrier alone, `75%` at launch |
| `SHIFT` | moves the analysis bands up or down by up to an octave, centred at no shift |
| `RELEASE` | the envelope follower's release time, log-spaced from about `5` ms at the left to `200` ms at the right: left tracks tightly so consonants articulate, right smooths into legato |
| `RES` | on page 2, the band-pass sharpness: wide bands at the left let a single note leak through every band, sharper narrows each band so a lone note is shaped instead, and the top of the travel rings |
| `ATTACK` | on page 2, the envelope follower's attack: how fast it rises to a modulator's note, a fast catch at the left and a slow swell at the right |
| `1/2` | which page of dials is up: page 1 is `MIX` `SHIFT` `RELEASE`, page 2 is `RES` `ATTACK` |
| `MOD` | the current source's door: `SAMPLE` opens the sample browser, `DEVICE` opens the sidechain card where `SELF` is the first row; the door is dark until the source has something behind it |
| `ON` | whether the vocoder runs at all; off is a bypass, not silence |

`SOURCE` is a **key**, not a dial: it sits beside the `MOD` door, and a press cycles `DEVICE ↔ SAMPLE`. A fresh vocoder
launches at `SOURCE` = `DEVICE` with no track picked — `SELF`, the vocoder listening to its own sound — `MIX` 75%, `SHIFT`
centred, `RELEASE` at about 22 ms, `RES` at the default sharpness (a band Q of 4) and `ATTACK` at about 22 ms, so it is a
vocoder with nothing to load and no track to choose.

`RES` and `ATTACK` sit on a **second page**, reached by the `1/2` key beside `SOURCE` and `MOD`: page 1 is `MIX` `SHIFT`
`RELEASE` and page 2 is `RES` `ATTACK` with the third cell blank. Like the amp's and the compressor's page key it is a
**view, not a setting**: `SOURCE`, `MOD` and `ON` keep their places on both pages, the page is never saved or learnable,
and it returns to page 1 when the kind changes.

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

`SOURCE=SAMPLE` makes `MOD` open the **sample browser**, the modal headed `CHOOSE A SAMPLE`, starting on the vocoder's own
sample store when there is one and the data directory otherwise. A **left sidebar** lists the quick-start points — `HOME`,
`DATA`, and the `VOCODER` and `PATCHES` stores when they exist — and a click on one navigates the listing there; the point
the listing is already on is lit. The right-hand listing is drawn in the card's readable text size and holds a `..` row for
the folder above, then the folders and the audio files this build's decoder reads — a WAV, an MP3, a FLAC, an OGG or an
M4A — folders first with a trailing `/`, then files, each sorted by name. A click on a folder, or on `..`, walks the
listing there; a click on a file selects it and **loops it through the output** so you hear it while you browse. The footer names the selected row (`SELECTED: <name>`,
or `NO FILE SELECTED` when none is) and holds `LOAD` and `CANCEL`: `LOAD` is lit only for a selected file, and it closes
the browser, clears the preview and takes that file; `CANCEL`, `Escape` or a click outside closes the browser and loads
nothing. A file that will not preview says `could not preview <name>: …` on the status line and plays nothing. The
sampler's own import opens the same browser ([`26-the-sampler`](26-the-sampler.md)). The browser carries no normalise key on
any door — normalisation is the explicit in-place `NORM STD` / `NORM MAX` action in the sampler edit card and the RE-PLAYER
sample card — so this footer keeps its `SELECTED: <name>` label beside `LOAD` and `CANCEL` unchanged.

![The sample browser: CHOOSE A SAMPLE, the HOME/DATA/VOCODER/PATCHES sidebar, the directory, the `..` row, a folder and two files with one selected, SELECTED: voice.wav, LOAD and CANCEL](img/sample-browser.png)

The loaded file is decoded, folded to mono — the modulator is analysed mono, as the sampler folds its files and the
compressor's key is a mono slice — and resampled to the engine's rate. A file already in the vocoder sample store is reused in place,
not copied again; a file from anywhere else is copied into the store in the data directory beside a taken name, never overwriting.
The slot plays the stored file.

**The whole sample loops**, from its first sample to its last and back to the top, always on while the slot is on; a new
file starts it from the top. There is no transport sync and no freeze.

The `MOD` door is lit while a file is loaded, and its tip reads `no sample loaded` while it is dark. A `SOURCE=SAMPLE` slot
with no file is a silent modulator, not an error: the dry half of `MIX` still passes, and a file that cannot be decoded
says why on the status line and loads nothing.

The sample is saved with the song or rack by **name** ([`25-the-effects`](25-the-effects.md)); a saved name whose file has
gone opens with a silent modulator and a notice naming it.

The store is swept when a session is saved: files in `vocoder/` that no slot in the session names are removed, named files are kept and non-store files are left alone. The sweep reads only the session being saved — a song that is not open does not keep its samples — and never touches anything outside `vocoder/`.

## Sixteen bands and the level

The bank is **16 log-spaced bands**, from 80 Hz to 8 kHz — a code constant, not a knob. Each band is a second-order
band-pass, and the modulator's band feeds a one-pole envelope follower. `SOURCE` picks which slice is analysed: the key
slice for `DEVICE` — the carrier's own input when no track is keyed, which is `SELF` — or the looped sample for `SAMPLE`.
`ATTACK` sets how fast each follower rises to a modulator's note and `RELEASE` sets how fast it falls — the same
log-spaced `5`–`200` ms for every band — so a fast attack catches a consonant and a right `RELEASE` lets each band's
level trail into the next. `RES` sets the band-pass sharpness across the whole bank: a log-spaced band Q from 2 at the
left to 12 at the right, 4 at launch, wide enough at the bottom that a lone note lights several bands and narrow enough at
the top that a band rings; the banks re-tune in place, keeping their state, so a turn bends rather than clicks.

Each band's envelope is compensated for its filter's noise bandwidth, and the set is normalised so the strongest band
passes at unity. That is the rule that keeps the carrier from being swallowed: the vocoded sum holds the carrier's own
level instead of losing it in sixteen band-passes, so a tone modulator passes the carrier's band at carrier level and a
broadband modulator keeps the bank's own gain. `MIX` then blends the untouched carrier back in: `0%` is the carrier
through, `100%` the vocoded carrier alone.

`ON` off is a **bypass**: the engine writes exact silence and forgets its filters and envelopes, and the strip passes its
own dry sound at unity.

## Learning and saving

The `SOURCE` key drives the slot's first knob, so it and the five dials are learnable through the slot's existing
effect-knob targets — `KNOB 1` through `KNOB 9` on a `TRACK FX` or `GLOBAL FX` row, with `SOURCE`, `MIX`, `SHIFT`, `RELEASE`,
`RES` and `ATTACK`). The shipped templates map the first three knob slots (`SOURCE`, `MIX` and `SHIFT`), so `RELEASE`,
`RES` and `ATTACK` are teachable by hand rather than in the default template; no new template row is needed. `MOD` is a
door, not a learnable control, like `SC`, and the `1/2` page key is a view.

Save version 43 records each slot's vocoder sample name beside its other fields; a version-42 document opens with no
sample on any slot.
