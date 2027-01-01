# The FM machine

![The FM machine's face](img/fm-face.png)

A fifth kind of device: **`FM`** is a six-operator, thirty-two-algorithm DX7-voice-compatible FM synth that uses the
pitched sampler's tone stage in place of samples. Add one with `+` on the strip and pick `FM`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it starts on `FM INIT`, first voice of the self-authored `TakkaAcid`
bank, playable at once.

The six tone dials are the 303's: `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and `ACCENT` shape the six-operator
sum exactly as they shape a sampler, and share one face height and caption baseline with the seventh cell. That cell is
`ALGO`, not `ZONE`: a recessed well painted in the normal face font with up/down keys choosing one of the thirty-two DX7 algorithms that wire the six operators together. Its keys wrap from `01` down to `32` and from `32` up to `01`; click the well
or either key to select it, then the keyboard's `up` and `down` arrows cycle the algorithms too. There is no `ZONE`, no sample, no trim editor and no waveform switch on an
FM machine. The tone row sits a little higher to make room for one row of three effect-style boxes beneath it: **`ADSR`**
first, then **`LFO1`** and **`LFO2`**. Each LFO box is titled inside the box, with its shape and destination keys on the left
under the heading, its `RATE`, `DEPTH` and `RETRIG` dials across the middle, and its `ON`/`OFF` switch on the right (`ON`
lit at launch; off gives zero modulation while the phase keeps running, and it is saved with the device, old sessions
opening it `ON`). The patch select button sits at the left of the `DEVICE` box's top row, with the `TR` transpose selector
to its right. The performance row is the shared three-box one ([`10-performance-row`](10-performance-row.md)): `DEVICE` on
the left (its patch heading and `TR` selector on top; no face keys on the FM machine), `PATTERN` in the middle (`COPY`
and `PASTE` in its heading spares, the `GRID` and `OCT` selectors on top, `SHUFFLE`, `CLEAR` and `REVERSE` below), and the
bordered `RANDOM` box at the right holding
`REPEAT RANDOM` and `BARS` in its top row, `NOW`, `DENSITY` (`50%`) and the `SCALE` picker (`CHROM`) in its bottom row, the
per-device `KEY` toggle at the bottom-left under the heading, and the per-device `MONO`/`POLY` mode key immediately right
of `KEY` (`POLY` unlit at launch, `MONO` lit), learnable as the device-scoped `ROLL MODE` toggle; while `KEY` is on with a
song key set, `FORCE NOW` stands in the `SCALE` cell. Each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`.

The **amp envelope** is the first box in that row: `ATTACK`, `DECAY` and `SUSTAIN` across its middle and `RELEASE` in its
right-hand column.

## The amp envelope

The four dials beneath the tone row are a per-machine VCA amp envelope laid over the DX7 operator sum. At their neutral
launch — `ATTACK` 0 ms, `SUSTAIN` 100 % and `RELEASE` 0 ms (amp `DECAY` sits at about 0.13 s but is inaudible while sustain
is 100 %) — the VCA is bypassed completely, so the DX7 operator envelopes still own amplitude, release and voice lifetime
and every existing DX7 patch sounds as it did. Old FM saves open on that neutral setting.

Move `ATTACK` off zero, lower `SUSTAIN` or raise `RELEASE` and the VCA engages, shaping each note's level after the DX7
operators and its filter tone stage. With the VCA active, the amp envelope owns the voice lifetime after key-up: `RELEASE`
holds the held DX7 source and fades it out over the chosen time, so a short release tightens a long DX7 tail and a long
release holds the source until the VCA release finishes. `RELEASE` at 0 ms on an active VCA is an immediate fade. The amp envelope belongs to the machine, not the patch: choosing a voice leaves the
row where you put it.

## Voices and the patch card

Click the patch heading (`FM INIT` at first, in the `DEVICE` box's top row) to open the `FM PATCH` card. Its title row has the bank selector (`BANK:
TakkaAcid` at first) and `IMPORT SYSEX`. Clicking the bank selector opens a menu of the twenty-one built-in banks, in this
order:

- `TakkaAcid` — this project's own bank, starting with `FM INIT`;
- `Master (EU/JP)`;
- `Keyboard & Plucked`;
- `Orchestral & Percussive`;
- `Synth, Complex & Effects`;
- `Master (US)`;
- `Keyboard & Plucked (2)`;
- `Orchestral & Percussive (2)`;
- `Synth, Complex & Effects (2)`;
- `Pianos & Mallets`, `Guitars & Basses`, `Plucked & Bells`, `Harps & Chimes` — the DX7II VRC1001 cartridge's four banks;
- `Brass & Strings`, `Brass & Woodwinds`, `Flutes & Leads`, `Strings & Orchestra` — the VRC1002 cartridge's four banks;
- `Drums & Percussion`, `Cymbals & Gongs`, `Taiko & Effects`, `Sound Effects` — the VRC1003 cartridge's four banks.

![The FM patch card with the bank menu open](img/fm-card.png)

The `(2)` titles are this app's labels for the second bank sharing the site's heading; the underlying files are unchanged.
Each built-in bank has thirty-two voices, and selecting a bank scopes the voice list to it and returns to page 1. A **`search`**
filter field sits between the title row and the voice list; typing there narrows the selected bank's voices and the bank-menu
titles case-insensitively, without searching across banks, and the bank selector still changes banks and shows the current
bank. Paging counts the filtered rows — a change of filter resets both lists to page 1, clearing the field restores the full
list, and `NOTHING MATCHES` is drawn in the voice area or in the bank menu when nothing matches. The bank menu starts below
the filter row, so the field stays usable while the menu is open; the menu pages its filtered titles with `PREV`/`NEXT`, a
`PAGE n / m` readout and the wheel over it — the twenty-one built-ins already overflow it. The voice list pages with `PREV`
and `NEXT`, the `PAGE n / m` readout says where you are, and the wheel scrolls a row at a time. Choosing a voice asks the
rack for that bank's voice; the playing voice is lit. The sampler and PolySampler `PATCH` cards, the JUNIOR, TEXZY, CEAZY and
CORGY patch cards and the CHOPPER's `BREAK BANKS` picker share this filter, its paging and its empty state; the eight factory ROM
banks and the twelve VRC cartridge banks are CC0 1.0 Universal data
from [Yamaha Black Boxes](https://yamahablackboxes.com/); the VRC banks are standard DX7-format files, so they load through
the same parser as the ROMs. Their hashes and provenance are in `rust/crates/acid-app/fm_banks/CREDITS.md`.

`IMPORT SYSEX` loads a DX7 single-voice or thirty-two-voice `.syx` file into the player's banks; a malformed file says why on
the status line and writes nothing. Imported banks join the dropdown after the twenty-one built-ins, under their own titles. A
saved session records the bank and voice, so names repeated across banks stay distinct; a saved bank or voice that has gone
falls back to `FM INIT` with a notice. Save version 29 keeps each FM device's bank, voice name and `ALGO` position with the
rest of the rack.

## Playing and programming

An FM machine is a pitched track: chords, the `ROLL` piano roll, the mini preview, `STEP` entry, `NOW`, `GRID`, copy
and paste work as they do on a `POLYSAMPLER` ([`27-the-poly-sampler`](27-the-poly-sampler.md)); in the roll, a held chord
waits for its last note to be released before it is written once and walked once, and the header's `LEN` selector sets the
length of newly step-entered chord notes. `NOW` and `REPEAT RANDOM` follow the `RANDOM` box's per-device mode key: in
`POLY` (the default) a chord progression — **2 chords below 1/3, 4 below 2/3, then 8 up to the grid size at 100%** (one
chord per cell) — and in `MONO` a single-note lead line in C2–B3 (MIDI 36–59), one note per cell at most; both leave the
step half alone and keep notes held past a narrower bar, from this device's `DENSITY` and `SCALE` — or the song key while
`KEY` is on, when the roll also marks its in-key rows. Clicking a pitch name in the roll gutter previews that note while held, and
the MIDI effects can drive it ([`25-the-effects`](25-the-effects.md)). Eight voices sound at once; a ninth steals the quietest voice, oldest on a tie. The
At the neutral amp-envelope launch the DX7 operator envelopes own the note lifetime, so a voice rings until its envelopes
finish instead of being cut by a sampler envelope; moving the amp envelope adds the post-DX7 VCA on top. The rack's two LFOs
add performance modulation too.

The six tone dials, `ALGO`, both LFO boxes' six controls and the four amp-envelope dials are learnable as explicit device
targets. `ALGO` is a selector, so a CC chooses an algorithm and a Note cycles to the next one; the LFO controls and amp dials
follow the sampler's dial/selector/toggle rules, with the `ON`/`OFF` switch a toggle appended after `RETRIG` at saved-target
index 5 ([`14-midi`](14-midi.md)). Every control in the `RANDOM` box is learnable as a device-scoped target: `REPEAT RANDOM`
and the `MONO`/`POLY` mode key (labelled `ROLL MODE` in the mapping browser) and the `KEY` toggle are toggles, `BARS` and `SCALE` are selectors
with pickup, `DENSITY` is a dial with pickup, `FORCE NOW` is a trigger that snaps this device's pattern into the song key and `NOW` is a trigger that rolls this device's pattern at once from its own
`DENSITY`, `SCALE` and mode (or the song key while `KEY` is on). The shipped templates do not map the amp dials, the LFO controls or the `RANDOM` box, so
learn them with `LEARN`.

The JUNIOR ([`31-the-junior`](31-the-junior.md)) is the warm-analog cousin: where the FM machine puts a DX7
operator sum through the 303's tone stage, the JUNIOR has its own DCO, cascaded-OTA filter and chorus.

The TEXZY ([`32-the-texzy`](32-the-texzy.md)) is its four-operator sibling on the same tone stage, with eight
selectable operator waveforms and eight algorithms.
