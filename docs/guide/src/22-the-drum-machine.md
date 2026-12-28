# The drum machine

![The drum machine's face](img/drum-face.png)

A second kind of device, in the same rack and on the same bar: **sixteen sample voices against the bar's steps**, where
the 303 has one voice against the same bar's steps. Add one with `+` on the strip and pick `DRUMS`
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); everything a rack does — the transport, the tempo, `REVERSE`, that
device's own transpose, the themes — it does to the drums the same way ([`05-the-three-cards`](05-the-three-cards.md) is the
cards, [`04-the-face`](04-the-face.md) the face the two machines share).

[`26-the-sampler`](26-the-sampler.md) is the third kind, and it is the other half of this one: pitched, polyphonic, with the 303's
tone section in front of the recordings instead of an oscillator.

## The grid

The grid is the editor. On a drum machine it takes the bottom of the knob band and the whole of the performance and step
bands the 303 uses — **one row per voice, one cell per step** — and the seven dials keep the top of the knob band (about 75
design px of it), with the grid starting directly under them. Its sixteen rows are the sixteen sounds, top to bottom:

| | | | |
|---|---|---|---|
| `KICK` | `SNR` | `RIM` | `CLAP` |
| `CHH` | `OHH` | `LOT` | `MID` |
| `HTOM` | `CRS` | `RDE` | `CWB` |
| `LCO` | `HCO` | `CLV` | `SHK` |

A click on a cell strikes that voice on that step; a click on a struck cell takes it off again. `SHIFT`-click accents it —
the 303's own accent gesture, louder and brighter — and an accent is printed brighter than a plain strike, so the pattern
reads at a glance. Every beat column is framed in the silk — every fourth step at `1/16`, every eighth at `1/32`, every
third at `1/8T` — and a `1/32` pattern is thirty-two columns wide ([`23-pattern-grids`](23-pattern-grids.md)).

**The playing column.** While the line runs, the column it is on is washed in the lamp — the 303's playhead, and a whole column
of it, because a column here *is* a step. The wash is laid over the cells rather than in place of them, so a column struck on all
sixteen rows still shows the line and the strikes still read through it, and the step you have selected keeps its border on top of
it. It is the step that sounds, so `REVERSE` runs the column right to left with the pattern; a stopped or paused machine shows no
playhead at all, the same rule as the 303's LEDs.

![The playing column](img/drum-playing.png)

Clicking a row's **label** selects that voice: its label becomes a lit plate in the accent, its row carries a faint band behind
the cells. The lit label is the only place the face names the selected voice: it prints no caption above its dials. Neither a
selection nor a mute makes a sound — `HIT` is how a voice is heard.
`SHIFT`-clicking the label **mutes** that voice: the label prints dim and the row's cells lose their accent, but they stay
readable, so a muted voice can be found and unmuted by eye.

`SHIFT` is the modifier throughout: a strike, an accent, a mute has a plain click and a `SHIFT`-click, never a menu.

The keyboard reaches the same selection: **`up` / `down` walk it up and down the grid** — the rows are the
grid's own order, `KICK` at the top. The walk selects and does not sound, like a click on a label. Held down, it repeats; it
stops at the top row and the bottom one rather than wrapping round. While a card is up the walk is spent, like the editing
keys, because a card is modal. The row above the grid is the rack's, so `shift+up` / `shift+down` are the tempo and
`shift+left` / `shift+right` the pattern.

**`h`** strikes the selected voice — the same hit as `HIT` — so a kit can be walked with the arrows and heard with one key. A
card does not stop it: a hit is a sound, not an edit. The other letters play nothing here — they are the 303's notes — apart
from the filter's `l`, `b` and `p`, below.

The step is edited the same way, one step over: **`left` / `right` move the selected step**, a lit column across the sixteen
rows, and **`enter` writes the selected voice into it** — silently, as a 303 step is written without a sound; a second `enter`
takes the hit off again. **`shift+enter`** is the grid's accent gesture, so an empty cell takes an accented hit, a plain strike
is accented and an accented one is taken off. The selection stays where it is after a write, unlike the 303's `STEP`, because a
step here holds sixteen voices and a hand writes several before moving on. `HIT` and `h` still play the voice without writing
it, either of them with the bar stopped or running.

## The dials

The seven knobs stay where the 303 puts them and are **the selected voice's**, not the machine's:

| Dial | What it does |
|---|---|
| `ATTACK` | how fast the voice's strike reaches full level |
| `DECAY` | how fast it falls from there to `SUSTAIN` |
| `SUSTAIN` | the level it holds while the voice is gated |
| `RELEASE` | how long it takes to fade once the gate closes |
| `CUT OFF` | the filter's corner, in the 303's own knob positions |
| `RESONANCE` | how much the corner is emphasised |
| `TUNE` | the voice's pitch, in semitones either way |

Beside the waveform switch's place is a three-way key, **`LP | BP | HP`** — low-pass, band-pass, high-pass, picked from the
keyboard with `l`, `b` and `p`. It is a different filter from the 303's on purpose (a state-variable one, where the 303's is a
ladder), but its cutoff and resonance are the 303's own knob positions, so a `BP` open hat and a `LP` kick are the same idea
heard two ways. **`HIT`** plays the selected voice once, stopped or running, which is how a voice is tuned without writing it
into the bar.

The letter that presses a control is underlined on it — `H` on `HIT`, `L`, `B` and `P` under the filter's three sides — so
the keyboard can be learned by eye and not only from this page. Every control in the row explains itself on hover: the
dials say what they do, and the filter key and `HIT` name the letter that presses them.

**`SHUFFLE`** is the odd one out and sits apart from the seven, between the filter key and `HIT`: it is not the voice's
dial, it is the **device's** swing — the same clock control the 303 keeps in its performance row, and it swings the drums
exactly as it swings a bass line.

A dial moved on a factory kit copies that kit under a free name and says so on the status line: the kits that ship are
read-only ([`19-a-devices-card`](19-a-devices-card.md#the-kit)).

## The kits

A drum machine's sound is a **kit**: sixteen voices, each with a sample and the dials above. The face no longer prints the
kit's name over the dials: the selected voice is the lit row in the grid, and the kit's name is on the device's hover tip —
the same line a strip cell's and mixer strip's name show, `Kit: <name>` (for example `Kit: 808`) — and on a drum machine's
card, which carries a `KIT` row an acid device's does not, with the same name; a click on the row opens the **kit browser**.

A drum machine arrives on `808`, the kit the app names as its default. `Init` is the name of a kit with sixteen voices and **no samples at
all** — the state a machine is in before any kit has been decoded — so `Kit: Init` on the hover tip means the machine has no
sound in it, not that the machine is broken.

![The kit browser](img/kit-browser.png)

Three kits ship — `808`, `909` and `Acoustic` — under `FACTORY`, each row marked `- READ ONLY`, and the player's own
under `MY KITS` with `IMPORT` and `CLOSE` along the bottom. A click on a row loads that kit into the device; while the kit
on the panel has edits that are not on disk, the first click only asks and the second one loads, the same two-click rule
as loading over an unsaved song.

`MY KITS` starts empty. A kit becomes a folder in the library the first time one of the factory kits is edited (the copy
above) and the session saved, or a folder of WAVs is imported: `<data>/kits/<name>/`, one WAV per sampled voice and a
`kit.json` naming them, so a kit can be copied, edited by hand and handed to someone else. A kit whose samples will not read
still loads: the voices that failed are silent and the status line names the file to replace. `kits/CREDITS.md` in the
repository records where every sample in the three that ship came from and that they are all CC0.

## The demos, as drums

`BANKS` is the same browser the 303 opens ([`12-songs-and-demos`](12-songs-and-demos.md)), with the same seven demo names
under the `DEMOS` chip — **Slow Acid**, **Hard Techno Acid**, **Blues**, **Rock**, **Funk**, **Acid Jazz** and **Fast Acid**.
On a drum machine a click
loads that demo's **drum bank** instead of a song: eight grooves into `A1` to `A8`, at the demo's shuffle and the tempo
the session already has, with this machine's kit and the session's name left alone. The acid line and its drums are two
halves of one variation, and a later round is where one gesture loads both.

A drum bank is patterns, not a song. The grooves last the session — a save writes whichever machines are in the rack
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)) — and the session's tempo stays where the player left it, because the
tempo is the whole rack's.

## Learning a drum control

`LEARN` teaches the selected voice's seven dials (`DRUM ATTACK` … `DRUM TUNE`), the three filter sides (`DRUM FILTER`),
`HIT`, the voice selector (`DRUM VOICE`) and the voice mute (`DRUM VOICE MUTE`). All of them follow the machine's selected
voice, and that selection is published per drum machine: a channel-routed controller can select and drive an unselected
machine's own voice without changing the face. On the grid's voice labels a normal click selects the voice and `shift`-click
toggles its mute; while `LEARN` is choosing, a label click picks `DRUM VOICE` and a `shift`-click picks `DRUM VOICE MUTE`
instead. Grid cells and step selection stay pattern edits and are not taught. A factory kit still copies itself under a
free name when a learned or clicked dial or filter moves ([`19-a-devices-card`](19-a-devices-card.md#the-kit)).

## The MIDI note map

A MIDI note arriving on a drum machine's own `PORTS` and `CHANNEL` ([`14-midi`](14-midi.md)) **strikes a voice**: the
sixteen voices are the **General MIDI percussion** note numbers, in the grid's own order, top row first, and a note outside
this table is ignored.

| | | | |
|---|---|---|---|
| `KICK` 36 | `SNR` 38 | `RIM` 37 | `CLAP` 39 |
| `CHH` 42 | `OHH` 46 | `LOT` 45 | `MID` 47 |
| `HTOM` 50 | `CRS` 49 | `RDE` 51 | `CWB` 56 |
| `LCO` 63 | `HCO` 62 | `CLV` 75 | `SHK` 82 |

A note plays the voice rather than writing a step — `enter`, a click on a cell, and a note-armed record pass are what write drum steps.

## What is not here

- **No notes from the keyboard.** No letter plays a note on a drum machine ([`15-keyboard`](15-keyboard.md)) — `h` strikes a
  voice, and nothing writes a pitch — and `STEP` lights and toggles while writing nothing. `up`/`down` move between its
  voices and `left`/`right` between its steps; `enter` writes that voice into that step and `shift+enter` accents it, and no
  letter writes a note. A controller teaches the selected voice's controls above, and MIDI notes play the kit on the General
  MIDI percussion numbers in [the note map above](#the-midi-note-map).
- **No step row, no performance row.** The grid's columns are the steps, and `OCT`, `CLEAR`, `NOW`, the density and the
  scale are the 303's; there is no `RANDOM` box on this face, nor the `DEVICE` or `PATTERN` boxes of the other faces — the
  drum face is unchanged for now (technical debt for a following round). `BANK`, `PATTERN`, `COPY`, `PASTE`, `SAVE`, `BANKS`, `STEP` and `SONG` keep their places on the switches row.
- **No layering.** A second strike on the same voice retriggers it rather than stacking a second copy; beyond that, a hat's
  choke group — the closed hat cuts the open one — is how the pair sounds like one hi-hat.
