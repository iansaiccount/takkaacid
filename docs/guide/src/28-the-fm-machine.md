# The FM machine

![The FM machine's face](img/fm-face.png)

A fifth kind of device: **`FM`** is a six-operator, thirty-two-algorithm DX7-voice-compatible FM synth that uses the
pitched sampler's tone stage in place of samples. Add one with `+` on the strip and pick `FM`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `FM INIT`, one of thirty-two original factory voices,
playable at once.

The six tone dials are the 303's: `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and `ACCENT` shape the six-operator
sum exactly as they shape a sampler, and share one face height and caption baseline with the seventh cell. That cell is
`ALGO`, not `ZONE`: a digital display with up/down keys choosing one of the thirty-two DX7 algorithms that wire the six operators together. Its keys wrap from `01` down to `32` and from `32` up to `01`; click the well
or either key to select it, then the keyboard's `up` and `down` arrows cycle the algorithms too. There is no `ZONE`, no sample, no trim editor and no waveform switch on an
FM machine. The two LFOs and their `RETRIG` dials sit in the LFO row, and the performance row is the shared one
([`10-performance-row`](10-performance-row.md)); its `SHUFFLE`, density and scale dials align under the second LFO's
`RATE`, `DEPTH` and `RETRIG` columns.

## Voices and the patch card

Click the patch heading (`FM INIT` at first) to open the FM card. `IMPORT SYSEX` loads a DX7 single-voice or
thirty-two-voice `.syx` file into the player's FM banks; a malformed file says why on the status line and writes nothing.
Below the import row are the thirty-two factory voices, then the voices of imported banks, with the playing voice lit.
The card pages through the list: `PREV` and `NEXT` turn pages, the `PAGE n / m` readout says where you are, and the wheel
still scrolls a row at a time. Choosing a row asks the rack for that voice; a saved session whose voice has gone falls
back to `FM INIT` with a notice.

The factory bank is this project's own: thirty-two original voices covering a spread of algorithms, not Yamaha or
community patch data. SysEx import is the supported way to bring a DX7 bank you already have; each imported 32-voice
bank joins the card and pages with the factory voices.

## Playing and programming

An FM machine is a pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `RANDOM`, `GRID`, copy
and paste work as they do on a `POLYSAMPLER` ([`27-the-poly-sampler`](27-the-poly-sampler.md)), `RANDOM` writes a chord
progression from the scale and density dials, clicking a pitch name in the roll gutter previews that note while held, and
the MIDI effects can drive it ([`25-the-effects`](25-the-effects.md)). Eight voices sound at once; a ninth steals the quietest voice, oldest on a tie. The
DX7 operator envelopes own the note lifetime, so a voice rings until its envelopes finish instead of being cut by a
second sampler envelope. The rack's two LFOs add performance modulation on top.

Save version 28 keeps each FM device's voice name and `ALGO` position with the rest of the rack.
