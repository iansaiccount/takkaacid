# The CEAZY

![The CEAZY's face: the three tone dials, the VIB WAVE, DCA KEY, DCW KEY and LINE pickers, the ADSR, WAVE and DETUNE boxes with WAVE 1, WAVE 2, OCTAVE, OCT and NOTE pickers and the FINE dial, the three-box performance band with the CEAZY INIT heading, the dim KEY toggle and the POLY mode key beside it, the mini preview and the bottom action row with ROLL](img/ceazy-face.png)

A tenth kind of device: **`CEAZY`** is a phase-distortion poly synth with two lines, eight waveforms, eight-step
rate/level envelopes and a vibrato LFO. It is inspired by the Casio CZ-101/CZ-1000: a cosine oscillator bent in phase by
the DCW envelope, with no filter and a mono output, so its character comes from the waveform, the bend and the envelopes
rather than a 303 tone stage. Add one with `+` on the strip and pick `CEAZY`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `CEAZY INIT`, first voice of the self-authored
`TakkaCeazy` bank, playable at once.

## The face

The first three cells of the tone row are the CEAZY's own dials, not the 303's: `VIB RATE`, `VIB DEPTH` and `VIB DELAY`,
running from 0 to 99.

The next four cells are pickers: each is a well with stacked up/down keys beside it that step and wrap through its
choices. Click the well or its arrows, or use the keyboard's `up`/`down` arrows once it is focused. In order they are:
`VIB WAVE`, showing `TRIANGLE`, `SAW UP`, `SAW DOWN` or `SQUARE` (heard when `VIB DEPTH` is above zero); `DCA KEY` and
`DCW KEY`, each showing `0` to `9` and acting on the **active line**: line 2 when `LINE` is `2`, otherwise line 1 — in
the paired modes they edit line 1, and line 2's own key follow stays patch-only; and `LINE`, showing `1`, `2`, `1+1'` or
`1+2'`. `DCA KEY` sets how much that line's DCA envelope speeds up on higher notes; `DCW KEY` sets how much that line's
phase bend follows the keyboard, closing toward a pure sine up the keyboard. `1` plays line 1 alone and `2` plays line 2
alone, each **eight voices**; `1+1'` plays line 1 with a detuned copy of line 1 and `1+2'` plays line 1 with detuned
line 2, each **four voices**.

Beneath the tone row sit three bordered boxes: `ADSR`, `WAVE` and `DETUNE`.

- **`ADSR`** is the shared four-dial box (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`), used here as a **live DCA macro**
  over the CEAZY patch's 8-step DCA envelopes. A voice's line-1 DCA envelope seeds the box (`CEAZY INIT`'s seed on a
  fresh device; choosing a voice re-seeds it). While the box still equals that seed, both lines play their own full
  8-step DCA envelopes untouched. Moving any `ADSR` dial overrides both lines' DCA envelopes with the ADSR shape until
  you choose another voice — the stored 8-step bytes are not rewritten. A moved box survives saving and loading the
  session.
- **`WAVE`** holds three arrow pickers `WAVE 1`, `WAVE 2` and `OCTAVE`, with two stacked keys `RING` and `NOISE` at the
  right. Each picker has stacked up/down keys beside a well: click either arrow to step and wrap through its choices. The
  compact wells show `SAW`, `SQR`, `PULSE`, `2SIN`, `SAWP` and `RES 1` to `RES 3` for the eight waveforms, with the full
  name in the hover tooltip. `WAVE 1` and `WAVE 2` choose line 1's and line 2's primary waveform from the eight: `SAW`,
  `SQUARE`, `PULSE`, `DOUBLE SINE`, `SAW PULSE`, `RESONANCE 1`, `RESONANCE 2` and `RESONANCE 3`. `WAVE 2` is heard when
  line 2 plays (`2` and `1+2'`); in `1+1'` the second line is a detuned copy of line 1. `OCTAVE` steps `-1`, `0` or
  `+1`, shifting the whole voice an octave. `RING` and `NOISE` are the modulation setting: both off means off, and
  clicking one sets it and clears the other. The keys always read and write the patch's modulation bits and never switch
  `LINE`; the bits stay stored when `LINE` is `1` or `2`, but ring and noise are audible only in the paired modes `1+1'`
  and `1+2'`, and switching back brings their effect back. `RING` multiplies the second line by the first; `NOISE` adds
  coarse noise-driven pitch jumps to the second line.
- **`DETUNE`** holds the arrow pickers `OCT` and `NOTE` and the `FINE` dial, with stacked `DOWN` and `UP` keys at the
  right; `FINE` is the only dial there. Click the picker arrows to step `OCT` through 0 to 3 whole octaves and `NOTE`
  through 0 to 11 semitones in the octave, wrapping at the ends; `FINE` is a dial from 0 to 60 sixtieth-semitone steps.
  The `DOWN` and `UP` keys choose the direction — clicking one lights it and turns the other off. The detune applies to
  the second line in the paired modes (`1+1'` and `1+2'`) and has no effect in `1` or `2`.

The patch heading sits at the left of the `DEVICE` box's top row with the `TR` transpose selector to its right, and prints
the playing voice's name (`CEAZY INIT` at first). `DEVICE`'s bottom row has no face keys on the CEAZY, as on the FM,
JUNIOR and TEXZY. The rest of the row is the shared three-box one
([`10-performance-row`](10-performance-row.md)): `PATTERN` in the middle and the bordered `RANDOM` box at the right
(`REPEAT RANDOM` and `BARS` on top, `NOW`, `DENSITY` and `SCALE` below, with the per-device `KEY` toggle at the
bottom-left under the heading and the per-device `POLY`/`MONO` mode key immediately right of `KEY`: `POLY` unlit at launch, `MONO` lit, learnable as the device-scoped `ROLL MODE` toggle;
each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`, and `FORCE NOW` stands in the `SCALE` cell while `KEY` is on
with a song key set). The mini preview and the bottom action row are the roll family's:
`ROLL` opens the piano roll, `STEP` entry, copy and paste, and the MIDI effects work as on a `POLYSAMPLER`
([`27-the-poly-sampler`](27-the-poly-sampler.md)).

The deep CEAZY parameters are **patch-only** and live in the voice, not on the face: each line's eight-step **DCA**
(amplitude), **DCW** (phase bend) and **DCO** (pitch) envelopes, with eight rate/level steps, a sustain point and an end
step; each line's **second ("window") waveform**; and line 2's own key follow. There is no per-step envelope editor on the
face this round — a voice loaded from the bank card or `IMPORT SYSEX` carries them as they were authored.

## How it sounds

The CEAZY is a functional **phase-distortion** voice, not a chip emulation: a cosine table is read through a phase
transfer function chosen by the waveform and shaped by the line's DCW bend. DCW at 0 is a pure sine and at 99 the
selected waveform in full; the bend is limited at high pitches so high notes approach a sine. The eight waveforms are all
distinct and audible — Saw, Square, Pulse, Double Sine and Saw Pulse, plus Resonance 1, 2 and 3, which are synchronised
sines with saw, triangle and trapezoid windows. Each line runs its own DCA, DCW and DCO envelopes; `DCA KEY` shortens a
line's DCA envelope on higher notes and `DCW KEY` reduces DCW's effect on higher notes. The vibrato LFO offers four
shapes with delay, rate and depth, and a note's pitch follows the device's `TR` transpose, the voice's `OCTAVE` and the
`DETUNE` on the second line.

A voice is one or two lines: eight voices sound in `1` and `2`, four in the paired `1+1'` and `1+2'`; beyond that a new
note steals the quietest voice, oldest on a tie. There is no filter, no chorus, no velocity-to-tone or
velocity-to-envelope response, no aftertouch and no key split: the phase-distortion oscillator and its envelopes are the
whole sound, and the output is mono (the mixer and effects supply stereo and effects).

## Voices and the patch card

Click the patch heading to open the `CEAZY PATCH` card. Its title row has the bank selector (`BANK: TakkaCeazy` at first)
and `IMPORT SYSEX`. The bank menu lists `TakkaCeazy`, then the ten bundled banks — `Bass`, `Lead`, `Organ`,
`Keys & Pluck`, `Bells & Mallets`, `Pads & Strings`, `Brass & Horns`, `Drums & Percussion`, `Sound FX` and
`User & Misc` — then any banks you have imported. The list pages with `PREV` and `NEXT`, the `PAGE n / m` readout says
where you are, and the wheel scrolls a row at a time. Choosing a voice asks the rack for that bank's voice; the playing
voice is lit, the heading takes the voice's name, and the `ADSR` box re-seeds from it.

`TakkaCeazy` is a self-authored 32-voice starter bank written for this project; its data is original, not licensed, and
shares no voice bytes with any bundled bank. `CEAZY INIT` comes first. `RAVE ORGAN` is modelled on the CZ-101 factory
preset #6 `ELEC. ORGAN` — a two-line, detuned square organ with vibrato, the rave-record organ target — and the rave
records are its inspiration. The rest are original basses, organs, keys, bells, pads, leads and two effects voices.

The ten bundled banks hold 232 voices in all: 70 in `Bass`, 22 in `Lead`, 3 in `Organ`, 10 in `Keys & Pluck`, 10 in
`Bells & Mallets`, 11 in `Pads & Strings`, 2 in `Brass & Horns`, 39 in `Drums & Percussion`, 55 in `Sound FX` and 10 in
`User & Misc`. They are curated from the public SynthLib CZ patch library at
<https://synthlib.com/brands/casio/instruments/casio-cz>, with each voice's source page and contributor recorded there and
in `rust/crates/acid-app/ceazy_banks/CREDITS.md` (contributors include Neutrikk, Stephane M, adam (synthlib),
Philip Wood, junefm, CZounds, Markcy and others). They are **not CC0 and not a Casio factory bank**: SynthLib's terms
grant it a licence to display and distribute contributed patches and do not grant a CC0/public-domain redistribution
licence, so the ten banks are bundled at the project owner's direction as a documented exception, with the source URL
and contributor recorded for every voice. CZ SysEx carries no voice name, so the bundled banks' names come from the
`.names` sidecar beside each `.syx`.

## `IMPORT SYSEX`

`IMPORT SYSEX` opens a `.syx` file picker (`Casio CZ SysEx` filter) and imports one CZ voice dump or a bank of them into
your own banks. It accepts the two voice-dump forms: the **264-byte dump-to-CZ** message (`0x20` command, a program byte
before the data) and the **263-byte dump-from-CZ** message (`0x30` command), in either form in one file. A voice is 128
logical bytes, sent as 256 nibble bytes, **low nibble first then high** (`0x5F` is `0F 05`). There is **no checksum**
and no bank message: a bank is single-voice messages concatenated in order. Messages from other manufacturers (Roland
`0x41`, Yamaha `0x43`), truncated messages and bytes outside a nibble are refused with a notice and write nothing; they
never cross-parse into a CEAZY bank.

An imported file is named after its file stem, upper-cased and sanitised (`my lead!.syx` becomes `MY LEAD`); a name
already taken lands beside as `MY LEAD 2` and never overwrites. The bank is written atomically to `<data>/ceazy/<name>.json`
under the data directory and joins the bank menu after the ten bundled banks. A voice imported this way carries no name,
so each is named by its 1-based position in the file's concatenation: `VOICE 01`, `VOICE 02`, and so on. A successful
import says `imported N CEAZY voices from <bank>` on the status line; a malformed file says `could not import SysEx:`
and why.

## Playing and programming

A CEAZY machine is a poly pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `NOW`, `GRID`,
copy and paste, and the MIDI effects work as they do on a `POLYSAMPLER`
([`27-the-poly-sampler`](27-the-poly-sampler.md), [`25-the-effects`](25-the-effects.md)). `NOW` and `REPEAT RANDOM`
follow this device's mode key: a chord progression in `POLY` (2 chords below 1/3, 4 below 2/3, then 8 up to the grid size
at 100%) or a single-note lead line in `MONO` (one note per cell at most, in C2–B3), from its `DENSITY` and `SCALE` — or
from the song key while `KEY` is on, when the roll also marks its in-key rows.

## Learning

The shared `ADSR` box keeps its ordinary amp-envelope targets (`AMP ATTACK`, `AMP DECAY`, `AMP SUSTAIN` and
`AMP RELEASE`), and the shared `RANDOM` box, `TR`, `SHUFFLE`, `REVERSE`, `OCT`, `STEP`, `ROLL` and `MIX` keep their
usual device-scoped targets on a CEAZY as on the other pitched faces. The CEAZY's own four dials and nine pickers
(`VIB WAVE`, `DCA KEY`, `DCW KEY`, `LINE`, `WAVE 1`, `WAVE 2`, `OCTAVE`, `OCT`, `NOTE`), its four box keys
(`RING`, `NOISE`, `DOWN`, `UP`), the patch heading, bank selector, card rows and `IMPORT SYSEX`
are **not learnable**: MIDI learn for the Ceazy-specific controls is deferred and not yet offered in this round, and no
shipped controller template maps them. Teach the shared targets with `LEARN` as on any other face
([`14-midi`](14-midi.md)).

## What a session keeps

The session file holds each CEAZY device's bank and voice, its `ADSR` box (so a moved box survives load), and its own
`DENSITY`, `SCALE`, `POLY`/`MONO` mode and `KEY`, with its kind and the rest of the device's settings. A saved bank or voice
that has gone falls back to `CEAZY INIT` with the notice `CEAZY voice <name> not found; playing CEAZY INIT`. Save version
57 keeps each CEAZY device's bank and voice with the rest of the rack. Imported banks live in `<data>/ceazy/<name>.json`
on their own.
