# The CORGY

![The CORGY's face: the six tone dials CUTOFF, VDF EG, KEY TRACK, VEL SENS, P MG INT and V MG INT beside the MODE selector, the ADSR box, the OSC box with OSC 1, OSC 2, INTERVAL, MONO and HOLD, the MOD box with OCT 1, OCT 2, DETUNE, P SYNC and V SYNC, the three-box performance band with the CORGY INIT heading, the dim KEY toggle and the POLY mode key beside it, the mini preview and the bottom action row with ROLL](img/corgy-face.png)

An eleventh kind of device: **`CORGY`** is a PCM workstation voice with two oscillators, a non-resonant low-pass VDF,
6-stage VDF and VDA envelopes, a pitch EG and pitch/VDF modulation generators. It is inspired by the 1988 Korg M1 AI
synthesis workstation — a functional compatibility voice in the rack, not a chip emulation. Add one with `+` on the
strip and pick `CORGY` ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `CORGY INIT`, first program of
the self-authored `TakkaCorgy` bank, playable at once.

## The face

The first six cells of the tone row are the CORGY's own dials, not the 303's:

- **`CUTOFF`** sets OSC 1's VDF cutoff from 0 to 99. The filter is a non-resonant low-pass, so there is no `RESONANCE`
  control on this face — the real M1 VDF has none either.
- **`VDF EG`** sets how far OSC 1's filter envelope sweeps the cutoff, 0 to 99.
- **`KEY TRACK`** sets how much OSC 1's cutoff follows the keyboard, from -99 to +99.
- **`VEL SENS`** sets how much playing velocity changes OSC 1's loudness, from -99 to +99.
- **`P MG INT`** sets the pitch modulation generator's vibrato depth, 0 to 99.
- **`V MG INT`** sets the filter modulation generator's sweep depth, 0 to 99.

The seventh cell is the `MODE` selector, a well with stacked up/down keys beside it that step and wrap through `SINGLE`
and `DOUBLE`. `SINGLE` plays OSC 1 alone with **sixteen voices**; `DOUBLE` layers OSC 2 with OSC 1 and plays **eight
voices**.

Beneath the tone row sit three bordered boxes: `ADSR`, `OSC` and `MOD`.

- **`ADSR`** is the shared four-dial box (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`), used here as a **live VDA macro**
  over both oscillators' 6-stage VDA envelopes. A voice's OSC 1 VDA envelope seeds the box (`CORGY INIT`'s seed on a
  fresh device; choosing a voice re-seeds it). While the box still equals that seed, both oscillators play their own
  full 6-stage VDA envelopes untouched. Moving any `ADSR` dial overrides both oscillators' VDA envelopes with the ADSR
  shape until you choose another voice — the stored 6-stage bytes are not rewritten. A moved box survives saving and
  loading the session.
- **`OSC`** holds three arrow pickers — `OSC 1`, `OSC 2` and `INTERVAL` — with two stacked keys `MONO` and `HOLD` at the
  right. Each picker has stacked up/down keys beside a well: click either arrow to step and wrap through its choices.
  `OSC 1` and `OSC 2` choose each oscillator's multisound from the 48-sound bank, wrapping at the ends; the well shows
  the compact name and the hover tooltip the full name. `OSC 2` is heard in `DOUBLE` mode. `INTERVAL` shifts OSC 2's
  pitch against OSC 1 in semitones from -12 to +12, wrapping at the ends, and also applies in `DOUBLE` only. `MONO`
  switches the voice assignment to one note at a time with last-note priority; `HOLD` keeps note-offs from releasing
  notes until `PANIC` clears them. Both keys light while on and read or write the patch's bits.
- **`MOD`** holds the arrow pickers `OCT 1` and `OCT 2`, the `DETUNE` dial, and the stacked keys `P SYNC` and `V SYNC`.
  `OCT 1` and `OCT 2` step each oscillator through `16'`, `8'` and `4'`, wrapping at the ends; `OCT 2` is heard in
  `DOUBLE` mode. `DETUNE` moves OSC 2 against OSC 1 in cents from -50 to +50 (the tooltip prints `ct`), heard in `DOUBLE`
  mode. `P SYNC` and `V SYNC` switch on the pitch and VDF modulation generators' key sync — restarting that generator on
  each new note — and both keys light while on.

The patch heading sits at the left of the `DEVICE` box's top row with the `TR` transpose selector to its right, and prints
the playing voice's name (`CORGY INIT` at first). `DEVICE`'s bottom row has no face keys on the CORGY, as on the FM,
JUNIOR, TEXZY and CEAZY. The rest of the row is the shared three-box one
([`10-performance-row`](10-performance-row.md)): `PATTERN` in the middle and the bordered `RANDOM` box at the right
(`REPEAT RANDOM` and `BARS` on top, `NOW`, `DENSITY` and `SCALE` below, with the per-device `KEY` toggle at the
bottom-left under the heading and the per-device `POLY`/`MONO` mode key immediately right of `KEY`: `POLY` unlit at launch, `MONO` lit, learnable as the device-scoped `ROLL MODE` toggle;
each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`, and `FORCE NOW` stands in the `SCALE` cell while `KEY` is on
with a song key set). The mini preview and the bottom action row are the roll family's:
`ROLL` opens the piano roll, `STEP` entry, copy and paste, and the MIDI effects work as on a `POLYSAMPLER`
([`27-the-poly-sampler`](27-the-poly-sampler.md)).

The deep CORGY parameters are **patch-only** and live in the voice, not on the face: each oscillator's full 6-stage
**VDF** and **VDA** envelope times and levels, each oscillator's **pitch EG**, both modulation generators' frequency,
delay, waveform (`TRIANGLE`, `SAW UP`, `SAW DOWN` or `SQUARE`) and which oscillators each drives, the VDF and VDA
keyboard centers and tracking, the EG time keyboard/velocity tracking and their switches, OSC 2's delay start, and the
aftertouch, joystick and effects bytes. There is no per-parameter envelope editor on the face this round — a voice loaded
from the bank card or `IMPORT SYSEX` carries them as they were authored. The aftertouch, joystick and effects bytes are
preserved for round-trips but are not live: the rack's effects supply the sound. A raw drums-mode program preserves its
mode byte and plays as a single-oscillator OSC 1 voice (a documented limitation; drum mode and drum kits are not
implemented).

## How it sounds

The CORGY is a functional **AI-synthesis** voice rendered in floating point at the engine sample rate, not a
bit-accurate emulation of the M1's custom chips. Its sample bank is 48 multisounds — 32 pitched and 16 percussion — each
with zones covering MIDI 0..=127; an oscillator selects one by its M1 multisound slot. Each oscillator plays its sample
with interpolation and looping where the sound sustains, pitched by the note, its octave (`16'`, `8'`, `4'`), OSC 2's
interval and detune, the pitch EG, the pitch MG and the device's `TR` transpose; OSC 2 may delay its start. The sample
then passes through a **non-resonant two-pole low-pass VDF** with cutoff, EG intensity, keyboard tracking, velocity
sensitivity, the VDF MG and EG time modulation, and through a VDA with level, velocity sensitivity, keyboard tracking
and its envelope. Both the VDF and VDA envelopes are 6-stage EGs; the pitch EG shapes pitch around the note. The two
MGs offer four waveforms with frequency, delay and intensity, and each can drive either oscillator. There is no
resonance control, no M1 internal effects DSP, no live aftertouch or joystick modulation and no key split; the output is
mono, with the mixer and effects supplying stereo and effects.

A voice is one oscillator in `SINGLE` (sixteen voices) or two in `DOUBLE` (eight voices); beyond that a new note steals
the quietest voice, oldest on a tie. `MONO` assignment plays one voice with last-note priority, and `HOLD` ignores
note-offs until `PANIC` or an all-notes-off clears them.

## Voices and the patch card

Click the patch heading to open the `CORGY PATCH` card. Its title row has the bank selector (`BANK: TakkaCorgy` at first)
and `IMPORT SYSEX`. The bank menu lists `TakkaCorgy`, then any banks you have imported — no other bank is bundled. The
shared list pages with `PREV` and `NEXT`, the `PAGE n / m` readout says where you are, and the wheel scrolls a row at a
time. Choosing a voice asks the rack for that bank's voice; the playing voice is lit, the heading takes the voice's name,
and the `ADSR` box re-seeds from it.

`TakkaCorgy` is a self-authored 41-program starter bank written for this project in the 143-byte M1 program layout; its
data is original, not licensed, and no Korg factory program bytes or names are bundled. `CORGY INIT` comes first.
`HOUSE ORG` is modelled on Organ 2, `PIANO STAB` on Piano 16 and `STARFIELD` on Universe — each written from scratch as
original parameter data. The rest are original basses, keys, strings, brass, pads, bells, leads and effects, plus four
Indian voices: `SITAR` (a plucked sitar with VDF bite, vibrato and velocity), `TABLA BAY` (a short low bayan stroke)
and `TABLA DAY` (a bright, velocity-sensitive dayan stroke), both built from the percussion multisounds, and `TANPURA`
(a slow-attack sustained drone on strings and koto tremolo with gentle vibrato). The last five are showcase keys for the
built-in classics: `RAVE PIANO` (a bright, percussive APiano for Italo house stabs), `SOLO PIANO` (an APiano with a
longer body and sustain), `TRIP KEYS` (a dark, detuned EPiano), `SOUL KEYS` (a warm, mellow EPiano) and `MOTOWN` (a
bright, short percussive piano).

The 48-multisound sample bank is a hybrid of **self-authored procedural PCM** and **CC0 recordings** already shipped in
the repository. The self-authored sounds — piano, DWGS piano, bass and bell, saw, square and pulse waves, voices, choir,
brass, sax, vibes, tubular, pan flute, fretless and synth bass, and magic organ among them — are synthesised in Rust at
the engine rate. The remaining sampled multisounds reuse the CC0 recordings in the `kits/samples` pool (from the
Versilian Community Sample Library and Sonic Pi's sample set) — organ, electric piano, strings, bowed guitar, flute,
marimba, sitar/koto, basses and bell — and the 16 percussion multisounds reuse the CC0 `808` kit WAVs. Every source and
licence is recorded in `rust/crates/acid-app/corgy_banks/CREDITS.md` (with the underlying recordings in
`kits/CREDITS.md`). No Korg ROM samples, ROM dumps or factory program/combo data are bundled.

CORGY is an independent, functional compatibility instrument written for takka-acid, **not affiliated with, endorsed by,
or sponsored by Korg**. Korg and M1 are trademarks of their respective owner and are named only to describe the program
layout, multisound mapping and SysEx compatibility.

## `IMPORT SYSEX`

`IMPORT SYSEX` opens a `.syx` file picker (`Korg M1 SysEx` filter) and imports program dumps into your own banks. It
accepts the three M1 program-bearing message forms, in one file and concatenated in any order:

- the **`0x40` program dump** — one 143-byte program sent as 164 packed bytes (170 bytes on the wire);
- the **`0x4C` all-program dump** — 100 programs (16,350 bytes on the wire);
- the **`0x50` all-data dump** — the standard full-size layout, from which the 100 programs are extracted; a well-packed
  dump whose layout is not the standard size is refused.

The framing is Korg's (`0x42` manufacturer, `0x19` M1 family, channel nibble accepted instead of 0) with **7-in-8
packing**: each group is a leading (MSB) header byte, one bit per data byte, followed by up to seven data bytes with bit 7
cleared. Messages from other manufacturers (Roland `0x41`, Yamaha `0x43`), other families, unsupported functions,
truncated or wrong-sized messages, bad packing and non-standard all-data layouts are refused with a notice and write
nothing; they never cross-parse into a CORGY bank. Raw program bytes are preserved, so untouched fields — including
aftertouch, joystick and effects bytes — round-trip exactly.

An imported file is named after its file stem, upper-cased and sanitised (`my lead!.syx` becomes `MY LEAD`); a name
already taken lands beside as `MY LEAD 2` and never overwrites. The bank is written atomically to `<data>/corgy/<name>.json`
under the data directory and joins the bank menu after `TakkaCorgy`, sorted by name. Each program's own 10-character name
names its voice — printable ASCII with runs of spaces collapsed — so imported voices usually arrive named by the programs
themselves; an unusable or empty name falls back to `VOICE nn` by its 1-based position in the bank, and a repeated name
takes the first free numeric suffix (`NAME 2`, `NAME 3`, …). No Korg factory data is bundled or redistributed: only the
files you choose to import are read. A successful import says `imported N CORGY voices from <bank>` on the status line;
a malformed file says `could not import SysEx:` and why.

## Loading Korg's factory preload

Korg publishes the M1's factory preload data on its own site:
<https://www.korg.com/us/support/download/software/1/139/3374/> (`M1 - Factory Preload Data`,
KORG USA). The page offers `M1_Preload.zip`, which contains a `.syx` file. The download is Korg's,
not takka-acid's: takka-acid neither bundles nor redistributes it.

To load it into a CORGY: download and unzip the archive from Korg, add a CORGY (or select one), click
its patch heading to open the `CORGY PATCH` card, and click `IMPORT SYSEX`. Choose the extracted
`.syx` file. The importer reads it locally and, if it is one of the accepted M1 program forms (`0x40`,
`0x4C` or the standard full-size `0x50` all-data dump), saves its programs as a user bank named after
the file in `<data>/corgy/<name>.json`; nothing is sent anywhere. A message form or layout the importer
does not accept is refused with a notice and writes nothing.

**Licence terms.** Korg's download is governed by Korg's Software Licensing Agreement on that page.
Korg grants the original purchaser a non-exclusive right to use the licensed program and data on
associated Korg product(s) and/or a single computer under their control, used by one person at a time.
The data is copyrighted; the agreement restricts duplicating, altering, modifying, renting, leasing,
reselling, assigning, loaning, sub-licensing, distributing or making derivative works of the program
(except one backup copy for restoring it), while carving out derivative works based on the data
file(s). Read the agreement on Korg's page before downloading; takka-acid does not grant any rights to
Korg's data, and importing a file does not change the licence it came with.

## Playing and programming

A CORGY machine is a poly pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `NOW`, `GRID`,
copy and paste, and the MIDI effects work as they do on a `POLYSAMPLER`
([`27-the-poly-sampler`](27-the-poly-sampler.md), [`25-the-effects`](25-the-effects.md)). `NOW` and `REPEAT RANDOM`
follow this device's mode key: a chord progression in `POLY` (2 chords below 1/3, 4 below 2/3, then 8 up to the grid size
at 100%) or a single-note lead line in `MONO` (one note per cell at most, in C2–B3), from its `DENSITY` and `SCALE` — or
from the song key while `KEY` is on, when the roll also marks its in-key rows.

## Learning

The shared `ADSR` box keeps its ordinary amp-envelope targets (`AMP ATTACK`, `AMP DECAY`, `AMP SUSTAIN` and
`AMP RELEASE`), and the shared `RANDOM` box, `TR`, `SHUFFLE`, `REVERSE`, `OCT`, `STEP`, `ROLL` and `MIX` keep their
usual device-scoped targets on a CORGY as on the other pitched faces. The CORGY's own seven dials, its six pickers
(`MODE`, `OSC 1`, `OSC 2`, `INTERVAL`, `OCT 1`, `OCT 2`), its four box keys (`MONO`, `HOLD`, `P SYNC`, `V SYNC`), the
patch heading, bank selector, card rows and `IMPORT SYSEX` are **not learnable**: MIDI learn for the CORGY-specific
controls is deferred and not yet offered in this round, and no shipped controller template maps them. Teach the shared
targets with `LEARN` as on any other face ([`14-midi`](14-midi.md)).

## What a session keeps

The session file holds each CORGY device's bank and voice, its `ADSR` box (so a moved box survives load), and its own
`DENSITY`, `SCALE`, `POLY`/`MONO` mode and `KEY`, with its kind and the rest of the device's settings. A saved bank or voice
that has gone falls back to `CORGY INIT` with the notice `CORGY voice <name> not found; playing CORGY INIT`. Save version
58 keeps each CORGY device's bank and voice with the rest of the rack. Imported banks live in `<data>/corgy/<name>.json`
on their own.
