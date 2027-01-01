# The JUNIOR

![The JUNIOR's face](img/junior-face.png)

A sixth kind of device: **`JUNIOR`** is a subtractive-analog polysynth — a DCO through a cascaded-OTA 24 dB low-pass
filter, a VCA and an ADSR, with an LFO and a two-mode chorus. It is inspired by the sound of the Roland Juno-106 and
compatible with Juno-106 single-patch and librarian SysEx banks imported through `IMPORT SYSEX`. It fills the warm-analog
pads and techno slot the FM-only lineup leaves open. Add one with `+` on the strip and pick `JUNIOR`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `JUNIOR INIT`, first voice of the self-authored
`TakkaJunior` bank, playable at once.

## The face

The six tone dials are the JUNIOR's own: `PWM`, `SUB`, `NOISE`, `CUT OFF`, `RES` and `ENV`. `PWM` sets the pulse width,
`SUB` the level of a square sub-oscillator an octave down, `NOISE` the white-noise source, `CUT OFF` and `RES` the
filter, and `ENV` how much the ADSR moves the filter. The seventh cell is `WAVE`, a selector with up/down keys choosing
`SAW` or `PULSE`; its keys wrap at the ends, click the well or either key to select it, then the keyboard's `up` and
`down` arrows cycle the waveform too.

Beneath the tone row sit the same three effect-style boxes as the other pitched faces, with the JUNIOR's own captions:

- **`ADSR`** — `ATTACK`, `DECAY`, `SUSTAIN` and `RELEASE`, the per-machine VCA amp envelope shared with the other
  pitched faces ([`28-the-fm-machine`](28-the-fm-machine.md)).
- **`LFO`** — `RATE`, `DELAY` and `TO DCO` (the LFO's depth on the oscillator).
- **`VCF`** — `TO VCF` (the LFO's depth on the filter), `KEY TRACK` and `LEVEL` (the VCA), with the two chorus keys
  `CHORUS I` and `CHORUS II` stacked at the right. Both keys unlit mean the chorus is off; clicking a lit key clears it.

The patch select button sits at the left of the `DEVICE` box's top row, with the `TR` transpose selector to its right, and
shows the playing voice's name (`JUNIOR INIT` at first). The rest of the row is the shared three-box one
([`10-performance-row`](10-performance-row.md)): `PATTERN` in the middle and `RANDOM` at the right, with no face keys in
`DEVICE`'s bottom row on the JUNIOR. The `RANDOM` box holds `REPEAT RANDOM` and `BARS` on top and `NOW`, `DENSITY` and
`SCALE` below, with the per-device `KEY` toggle at the bottom-left under the heading and the per-device `MONO`/`POLY` mode
key immediately right of `KEY` (`POLY` unlit at launch,
`MONO` lit); each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`, and the mode key is learnable as the device-scoped `ROLL MODE` toggle. While `KEY` is on with a song key set, `FORCE NOW` stands in the `SCALE` cell.

## Voices and the patch card

Click the patch heading to open the `JUNIOR PATCH` card. Its title row has the bank selector (`BANK: TakkaJunior` at first)
and `IMPORT SYSEX`. `TakkaJunior` is a self-authored 32-voice starter bank written for this project — its data is original,
not licensed. The `Factory` bank is the Roland Juno-106 factory preset bank: all 128 presets, `Accordion` through
`Xylophone`, converted from a downloaded librarian file; its source is recorded in `junior_banks/CREDITS.md`. It ships
split into ten `Factory ...` instrument sections — `Factory Bass`, `Factory Brass`, `Factory Keys`, `Factory Plucked`,
`Factory Organ`, `Factory Strings`, `Factory Winds`, `Factory Percussion`, `Factory Synth & Pads` and `Factory Effects`.
Each section is one or two pages in the twelve-row card, and all 128 presets are still there:
`Accordion` is in `Factory Winds` and `Xylophone` is in `Factory Percussion`. No CC0 or public-domain Juno-106 bank
exists, so no community archive (the `Orion`/`Junolib` collections) is bundled. The `TakkaJunior` voices are named
(`JUNIOR INIT` first, then pads, strings, brass, basses, techno stabs, plucks, leads, keys and organs).

Choosing a voice asks the rack for that bank's voice; the playing voice is lit. The list pages with `PREV` and `NEXT`,
the `PAGE n / m` readout says where you are, and the wheel scrolls a row at a time.

`IMPORT SYSEX` loads a Juno-106 `.syx` single-patch dump — or a librarian file of concatenated single patches — into the
player's banks; a malformed file says why on the status line and writes nothing. A Juno-106 dump carries no voice names,
so an imported bank names each voice by its 1-based position (`VOICE 01`, `VOICE 02`, …).
Imported banks join the dropdown after `TakkaJunior` and the ten factory sections, under their own titles, and an import
never overwrites a taken name. A saved session records the bank and voice; a saved bank or voice that has gone falls back
to `JUNIOR INIT` with a notice. Save version 41 keeps each JUNIOR device's bank and voice with the rest of the rack.

## Playing and programming

A JUNIOR machine is a poly pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `NOW`, `GRID`,
copy and paste, and the MIDI effects work as they do on a `POLYSAMPLER`
([`27-the-poly-sampler`](27-the-poly-sampler.md), [`25-the-effects`](25-the-effects.md)). `NOW` and `REPEAT RANDOM`
follow this device's mode key: a chord progression in `POLY` (2 chords below 1/3, 4 below 2/3, then 8 up to the grid size
at 100%) or a single-note lead line in `MONO` (one note per cell at most, in C2–B3), from its `DENSITY` and `SCALE` — or
from the song key while `KEY` is on, when the roll also marks its in-key rows.
Six voices sound at once; a seventh steals the quietest voice, oldest on a tie.

The JUNIOR has no tone stage borrowed from the 303: its patch is the one source for the oscillator, filter, LFO and
chorus. Choosing a voice seeds the `ADSR` box from that voice's attack, decay, sustain and release, so the box shows
the voice's own envelope; moving the box is then the live envelope, and the voice's stored values reapply next time you
choose it. The rack's two LFOs are not offered on this face; the patch's `LFO` box owns its rate and delay, and it is the
JUNIOR's own box — the shared effect-style `LFO1`/`LFO2` boxes and their `ON`/`OFF` switch are not on this face.

The twelve dials (`PWM`, `SUB`, `NOISE`, `CUT OFF`, `RES`, `ENV`, `RATE`, `DELAY`, `TO DCO`, `TO VCF`, `KEY TRACK` and
`LEVEL`), the `WAVE` selector and the `CHORUS I`/`CHORUS II` keys are learnable as explicit device targets. `WAVE` is a
selector, so a CC chooses a waveform and a Note cycles to the next one ([`14-midi`](14-midi.md)). Every control in the
`RANDOM` box is learnable as a device-scoped target: `REPEAT RANDOM`, the `MONO`/`POLY` mode key (labelled `ROLL MODE`
in the mapping browser) and the `KEY` toggle are toggles, `BARS` and `SCALE` are selectors with pickup, `DENSITY` is a dial with pickup, `FORCE NOW` is a trigger that snaps this device's pattern into the song key and
`NOW` is a trigger that rolls this device's pattern at once from its own `DENSITY`, `SCALE` and mode (or the song key while
`KEY` is on). The shipped
templates do not map the JUNIOR's controls or the `RANDOM` box, so learn them with `LEARN`.

The TEXZY ([`32-the-texzy`](32-the-texzy.md)) fills the digital-FM slot beside the JUNIOR: four operators, eight
selectable operator waveforms and eight algorithms on the FM machine's 303 tone stage.
