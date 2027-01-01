# The TEXZY

![The TEXZY's face](img/texzy-face.png)

A seventh kind of device: **`TEXZY`** is a four-operator, eight-algorithm FM synth with eight selectable waveforms per
operator. It is inspired by the sound of the Yamaha TX81Z and compatible with TX81Z VCED/ACED/VMEM SysEx data — the
four factory banks A–D bundled here and user-imported 32-voice VMEM banks loaded through `IMPORT SYSEX`. It fills the
gritty-digital FM / `LatelyBass` techno slot the FM-only lineup lacks. Add one with `+` on the strip and pick `TEXZY`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `TEXZY INIT`, first voice of the self-authored
`TakkaTexzy` bank, playable at once.

## The face

The face is the FM face: its six tone dials are the 303's, `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and
`ACCENT`, shaping the four-operator sum through the same output stage as a sampler. The seventh cell is `ALGO`, a
recessed well painted in the normal face font with up/down keys choosing one of the eight TEXZY algorithms that wire the four operators together. Its
keys wrap from `01` down to `08` and from `08` up to `01`; click the well or either key to select it, then the
keyboard's `up` and `down` arrows cycle the algorithms too. There is no `ZONE`, no sample, no trim editor and no
waveform switch on the face: the TEXZY-specific per-operator parameters — each operator's waveform of eight, its
frequency ratio or fixed frequency, its level and envelope — live in the patch, not on the face.

Beneath the tone row sit the same three effect-style boxes as the FM machine ([`28-the-fm-machine`](28-the-fm-machine.md)):
**`ADSR`** first, with `ATTACK`, `DECAY`, `SUSTAIN` and `RELEASE`, then **`LFO1`** and **`LFO2`**, each titled inside
the box with its shape and destination keys on the left under the heading, its `RATE`, `DEPTH` and `RETRIG` dials across the
middle and its `ON`/`OFF` switch on the right (`ON` lit at launch; off gives zero modulation while the phase keeps running,
and it is saved with the device, old sessions opening it `ON`). The patch select button sits at the left of the `DEVICE`
box's top row, with the `TR` transpose selector to its right, and shows the playing voice's name (`TEXZY INIT` at first).
The rest of the row is the shared three-box one ([`10-performance-row`](10-performance-row.md)): `PATTERN` in the middle
and the bordered `RANDOM` box at the right (`REPEAT RANDOM` and `BARS` on top, `NOW`, `DENSITY` and `SCALE` below, the
per-device `KEY` toggle at the bottom-left under the heading, and the per-device `MONO`/`POLY` mode key immediately right of
`KEY`: `POLY` unlit at launch, `MONO` lit, learnable as
the device-scoped `ROLL MODE` toggle; each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`, and `FORCE NOW` stands in the `SCALE` cell while `KEY` is on with a song key set), with no face keys in
`DEVICE`'s bottom row on the TEXZY.

## The amp envelope

The four dials of the `ADSR` box are a per-machine VCA amp envelope laid over the four-operator FM sum. At their neutral
launch — `ATTACK` 0 ms, `SUSTAIN` 100 % and `RELEASE` 0 ms (amp `DECAY` sits at about 0.13 s but is inaudible while
sustain is 100 %) — the VCA is bypassed completely, so the TEXZY operator envelopes still own amplitude, release and
voice lifetime and every voice sounds as it was authored. Old saves open on that neutral setting.

Move `ATTACK` off zero, lower `SUSTAIN` or raise `RELEASE` and the VCA engages, shaping each note's level after the
TEXZY operators and its filter tone stage. With the VCA active, the amp envelope owns the voice lifetime after key-up:
`RELEASE` holds the held operator sum and fades it out over the chosen time, so a short release tightens a long tail
and a long release holds the source until the VCA release finishes. `RELEASE` at 0 ms on an active VCA is an immediate
fade. The amp envelope belongs to the machine, not the patch: choosing a voice leaves the row where you put it.

## Voices and the patch card

Click the patch heading (`TEXZY INIT` at first, in the `DEVICE` box's top row) to open the
`TEXZY PATCH` card. Its title row has the bank selector (`BANK: TakkaTexzy` at first) and `IMPORT SYSEX`. Five built-in
banks
ship. `TakkaTexzy` is a self-authored 32-voice starter bank written for this project — its data is original, not
licensed — with `TEXZY INIT` first, then basses, keys, plucks, bells, leads, horns, brass, pads and two percussion
voices. `Factory A`, `Factory B`, `Factory C` and `Factory D` are the four Yamaha TX81Z factory preset banks: 32 voices
each, 128 presets in total, © Yamaha, with their source recorded in `rust/crates/acid-app/texzy_banks/CREDITS.md`. No
CC0 or public-domain TX81Z bank exists, so no community archive is bundled; community banks stay import-only through
`IMPORT SYSEX`.

Choosing a voice asks the rack for that bank's voice; the playing voice is lit. The list pages with `PREV` and `NEXT`,
the `PAGE n / m` readout says where you are, and the wheel scrolls a row at a time.

`IMPORT SYSEX` loads a TX81Z 32-voice VMEM `.syx` bank file into the player's banks; a malformed file says why on the status
line and writes nothing. A TX81Z voice carries its name inline, so each imported voice keeps its own name. Imported
banks join the dropdown after the five built-ins, under their own titles, and an import never overwrites a taken name.
A saved session records the bank and voice; a saved bank or voice that has gone falls back to `TEXZY INIT` with a
notice. Save version 42 keeps each TEXZY device's bank, voice name and `ALGO` position with the rest of the rack.

## Playing and programming

A TEXZY machine is a poly pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `NOW`,
`GRID`, copy and paste, and the MIDI effects work as they do on a `POLYSAMPLER`
([`27-the-poly-sampler`](27-the-poly-sampler.md), [`25-the-effects`](25-the-effects.md)). `NOW` and `REPEAT RANDOM`
follow this device's mode key: a chord progression in `POLY` (2 chords below 1/3, 4 below 2/3, then 8 up to the grid size
at 100%) or a single-note lead line in `MONO` (one note per cell at most, in C2–B3), from its `DENSITY` and `SCALE` — or
from the song key while `KEY` is on, when the roll also marks its in-key rows.
Eight voices sound at once; a ninth steals the quietest voice, oldest on a tie. At the neutral amp-envelope launch the TEXZY operator envelopes own
the note lifetime, so a voice rings until its envelopes finish instead of being cut by a sampler envelope; moving the
amp envelope adds the post-FM VCA on top. The rack's two LFOs add performance modulation too.

The six tone dials, `ALGO`, both LFO boxes' six controls and the four amp-envelope dials are learnable as explicit
device targets. `ALGO` is a selector, so a CC chooses an algorithm and a Note cycles to the next one; the LFO controls
and amp dials follow the sampler's dial/selector/toggle rules, with the `ON`/`OFF` switch a toggle appended after `RETRIG`
at saved-target index 5 ([`14-midi`](14-midi.md)). Every control in the `RANDOM` box is learnable as a device-scoped
target: `REPEAT RANDOM`, the `MONO`/`POLY` mode key (labelled `ROLL MODE` in the mapping browser) and the `KEY` toggle are toggles, `BARS`
and `SCALE` are selectors with pickup, `DENSITY` is a dial with pickup, `FORCE NOW` is a trigger that snaps this device's pattern into the song key and `NOW` is a trigger that rolls this device's
pattern at once from its own `DENSITY`, `SCALE` and mode (or the song key while `KEY` is on). The shipped templates do not map `ALGO`, the amp dials, the LFO
controls or the `RANDOM` box, so learn them with `LEARN`.

The FM machine ([`28-the-fm-machine`](28-the-fm-machine.md)) is its six-operator DX7 sibling on the same tone stage;
the JUNIOR ([`31-the-junior`](31-the-junior.md)) is the warm-analog cousin.
