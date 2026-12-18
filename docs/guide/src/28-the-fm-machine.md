# The FM machine

![The FM machine's face](img/fm-face.png)

A fifth kind of device: **`FM`** is a six-operator, thirty-two-algorithm DX7-voice-compatible FM synth that uses the
pitched sampler's tone stage in place of samples. Add one with `+` on the strip and pick `FM`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `FM INIT`, first voice of the self-authored `TakkaAcid`
bank, playable at once.

The six tone dials are the 303's: `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and `ACCENT` shape the six-operator
sum exactly as they shape a sampler, and share one face height and caption baseline with the seventh cell. That cell is
`ALGO`, not `ZONE`: a digital display with up/down keys choosing one of the thirty-two DX7 algorithms that wire the six operators together. Its keys wrap from `01` down to `32` and from `32` up to `01`; click the well
or either key to select it, then the keyboard's `up` and `down` arrows cycle the algorithms too. There is no `ZONE`, no sample, no trim editor and no waveform switch on an
FM machine. The two LFOs and their `RETRIG` dials sit in the LFO row, and the performance row is the shared one
([`10-performance-row`](10-performance-row.md)); its `SHUFFLE`, density and scale dials align under the second LFO's
`RATE`, `DEPTH` and `RETRIG` columns.

## Voices and the patch card

Click the patch heading (`FM INIT` at first) to open the `FM PATCH` card. Its title row has the bank selector (`BANK:
TakkaAcid` at first) and `IMPORT SYSEX`. Clicking the bank selector opens a menu of the nine built-in banks, in this
order:

- `TakkaAcid` — this project's own bank, starting with `FM INIT`;
- `Master (EU/JP)`;
- `Keyboard & Plucked`;
- `Orchestral & Percussive`;
- `Synth, Complex & Effects`;
- `Master (US)`;
- `Keyboard & Plucked (2)`;
- `Orchestral & Percussive (2)`;
- `Synth, Complex & Effects (2)`.

![The FM patch card with the bank menu open](img/fm-card.png)

The `(2)` titles are this app's labels for the second bank sharing the site's heading; the underlying files are unchanged.
Each built-in bank has thirty-two voices, and selecting a bank scopes the voice list to it and returns to page 1. When imported
banks overflow the menu, the menu itself pages with `PREV`/`NEXT`, a `PAGE n / m` readout and the wheel over it. The list
pages with `PREV` and `NEXT`, the `PAGE n / m` readout says where you are, and the wheel scrolls a row at a time. Choosing a
voice asks the rack for that bank's voice; the playing voice is lit. The eight factory ROM banks are CC0 1.0 Universal data
from [Yamaha Black Boxes](https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/); their hashes and
provenance are in `rust/crates/acid-app/fm_banks/CREDITS.md`.

`IMPORT SYSEX` loads a DX7 single-voice or thirty-two-voice `.syx` file into the player's banks; a malformed file says why on
the status line and writes nothing. Imported banks join the dropdown after the nine built-ins, under their own titles. A
saved session records the bank and voice, so names repeated across banks stay distinct; a saved bank or voice that has gone
falls back to `FM INIT` with a notice. Save version 29 keeps each FM device's bank, voice name and `ALGO` position with the
rest of the rack.

## Playing and programming

An FM machine is a pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `RANDOM`, `GRID`, copy
and paste work as they do on a `POLYSAMPLER` ([`27-the-poly-sampler`](27-the-poly-sampler.md)); in the roll, a held chord
waits for its last note to be released before it is written once and walked once, and the header's `LEN` selector sets the
length of newly step-entered chord notes. `RANDOM` writes a chord
progression from the scale and density dials, clicking a pitch name in the roll gutter previews that note while held, and
the MIDI effects can drive it ([`25-the-effects`](25-the-effects.md)). Eight voices sound at once; a ninth steals the quietest voice, oldest on a tie. The
DX7 operator envelopes own the note lifetime, so a voice rings until its envelopes finish instead of being cut by a
second sampler envelope. The rack's two LFOs add performance modulation on top.

The six tone dials, `ALGO` and both LFO rows' five controls are learnable as explicit device targets. `ALGO` is a selector,
so a CC chooses an algorithm and a Note cycles to the next one; the LFO controls follow the sampler's dial/selector rules
([`14-midi`](14-midi.md)).
