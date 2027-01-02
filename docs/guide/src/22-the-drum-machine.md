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

The grid is the editor. On a drum machine it takes the bottom of the knob band and the whole of the step band the 303
uses — **one row per voice, one cell per step** — and the seven dials keep the top of the knob band (about 75
design px of it), with the grid starting directly under them. The grid ends ten design px above the three boxes
(`DEVICE`, `PATTERN` and `RANDOM`) in the band above the bottom action row that every face shares. Its sixteen rows are the
sixteen sounds, top to bottom:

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

**The triggered row flashes.** When the pattern, `HIT` or `h`, or a MIDI pad fires a voice, that row lights for a moment: its
label becomes an accent plate, its row band brightens and the row is outlined in the accent, so the row that sounded is
visible even when it is not the selected one. The flash follows the trigger row, so a `SWAP` mapping marks the row whose
hit fired rather than the voice it plays, and the row returns to rest after about 140 ms. A live MIDI pad wakes an idle panel to
show its flash.

![The playing column](img/drum-playing.png)

Clicking a row's **label** selects that voice: its label becomes a lit plate in the accent, its row carries a faint band behind
the cells. The lit label is the only place the face names the selected voice: it prints no caption above its dials. When a
`SWAP` mapping is set, each row's label names the voice that row now plays. Neither a
selection nor a mute makes a sound — `HIT` is how a voice is heard.
`SHIFT`-clicking the label **mutes** that voice: the label prints dim and the row's cells lose their accent, but they stay
readable, so a muted voice can be found and unmuted by eye.

At the left of every row's label is a small **group button** showing `OFF`, `1`, `2`, `3` or `4`; a click cycles `OFF` to
`1` to `2` to `3` to `4` and back to `OFF`. A hit in a group fades every other voice in the same group through its
release, so the last hit is the one heard: with both hats in group `1`, the closed hat cuts the open hat. Voices not in a
group (`OFF`) are unaffected, and neither chokes nor is choked. The factory kits ship `CHH` and `OHH` in group `1`. A
click on the group button does not select or sound the voice, and the button is not learnable; its hover tip is titled
`GROUP`.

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

**`STEP`** works on the drums through MIDI: with `STEP` lit (or `shift` held) a GM drum MIDI note writes its voice's hit
into the selected step — a hard enough hit accents it — and the matching note-off walks the selection while `STEP` is lit,
so a pad types a drum line. A note outside the General MIDI table is ignored, and with `STEP` off a MIDI note only plays
live. Computer keyboard letters still write no drum steps.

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

Beside the waveform switch's place is the **filter picker**: an arrow selector as tall as the voice dials whose stacked
up/down keys wrap the three filter sides in order, `LP`, `BP`, `HP`, `LP` again, and whose value well prints the current side and the
dim caption `FLT`. It is a different filter from the 303's on purpose (a state-variable one, where the 303's is a
ladder), but its cutoff and resonance are the 303's own knob positions, so a `BP` open hat and a `LP` kick are the same idea
heard two ways. The **`l`, `b` and `p`** keys pick the low, band and high side directly, and the picker's tooltip names
them. **`HIT`** plays the selected voice once, stopped or running, which is how a voice is tuned without writing it
into the bar.

The letter that presses a control is underlined on it — `H` on `HIT` — while the filter's tooltip names the `l`, `b` and
`p` keys, so the keyboard can be learned by eye and not only from this page. Every control in the row explains itself on
hover: the dials say what they do, and the filter picker and `HIT` name what they do and which keys press them.

**`SHUFFLE`** is the device's swing and lives in the `PATTERN` box's bottom row, at the left with its dial face aligned to
the `GRID` selector's left edge: it is not a voice's dial, it is the same clock control the 303 keeps there, and it swings
the drums exactly as it swings a bass line. The dial row beside it holds the seven voice dials, the filter picker and
`HIT`.

## `SWAP` and `RESET`

The `RANDOM` box's bottom-right cell holds **`SWAP`**, and a small **`RESET`** key sits at the bottom-left of the heading
column; there is no scale picker, no `KEY` toggle, no `FORCE NOW` and no mode key on this face, and the song key does not
affect the drum machine's hits. With `SWAP` off, `NOW` and each `REPEAT RANDOM` cadence
roll hit masks at `DENSITY`: every voice on every step of the bar strikes at that probability, a surviving hit keeps its
accent, new hits are plain, and at least one plain `KICK` on step 0 is guaranteed when none lands. With `SWAP` lit, `NOW`
and each cadence reshuffle the machine's voice mapping instead — a random permutation of the sixteen trigger rows to the
sixteen voices — and leave the pattern alone; `DENSITY` is dimmed and face-inert while `SWAP` is lit (its stored value is
kept, and learned or controller writes still update it). `RESET` restores identity (every row on its own voice) and leaves
`SWAP` as set. Toggling `SWAP`, reshuffling and `RESET` are runtime performance state: they mark nothing unsaved, the
mapping is not saved with the session, and a song or device load puts it back to identity. While a mapping is set, each
row's label names the voice it now plays, each row's group button resolves and edits that mapped voice like the label's
mute and the dials, the selected row's dials, filter and mute resolve and edit that mapped voice, and sequenced steps,
`HIT` and live MIDI all play the mapped voice.

A dial moved on a factory kit copies that kit under a free name and says so on the status line: the factory kits are
read-only ([`19-a-devices-card`](19-a-devices-card.md#the-kit)).

## The kits

A drum machine's sound is a **kit**: sixteen voices, each with a sample and the dials above. The face prints no kit name
over the dials: the selected voice is the lit row in the grid, and the kit's name is in the kit picker at the left of the
`DEVICE` box's top row, on the device's hover tip — the same line a strip cell's and mixer strip's name show, `Kit: <name>`
(for example `Kit: 808`) — and on a drum machine's card, which carries a `KIT` row an acid device's does not, with the same
name. A click on the kit picker or the card's `KIT` row opens the **kit browser**; the picker is not learnable, like the
other heading buttons.

A drum machine arrives on `808`, the kit the app names as its default. `Init` is the name of a kit with sixteen voices and **no samples at
all** — the state a machine is in before any kit has been decoded — so `Kit: Init` on the hover tip means the machine has no
sound in it, not that the machine is broken.

![The kit browser](img/kit-browser.png)

Sixteen kits ship — `606`, `707`, `727`, `808`, `909`, `Acoustic`, `African`, `Bahia`, `Darbuka`, `Forro`, `LinnDrum`, `Oddity`,
`RX5`, `Samba`, `Synth Perc` and `Vox` — under `FACTORY`, each row marked `- READ ONLY`, and the player's own under
`MY KITS` with `IMPORT` and `CLOSE` along the bottom. `606`, `707`, `727`, `808`, `909`, `LinnDrum`, `RX5` and `Synth Perc`
are electronic drum-machine kits, `Acoustic` is recorded drums and percussion, `African`, `Darbuka`, `Samba` and `Bahia` are
hand-percussion kits, `Vox` is a vocal kit whose phrases run up to 3.0 s, and `Oddity` is a self-authored kit synthesised by
`src/oddity_kit.rs` and written by `examples/oddity_kit.rs`. `Forro` is a self-authored forró kit — zabumba, bacalhau,
triangle, pandeiro and ganzá — synthesised by `src/forro_kit.rs` and written by `examples/forro_samples.rs`. A click on a row
loads that kit into the device; while the kit
on the panel has edits that are not on disk, the first click only asks and the second one loads, the same two-click rule
as loading over an unsaved song.

`MY KITS` starts empty. A kit becomes a folder in the library the first time one of the factory kits is edited (the copy
above) and the session saved, or a folder of WAVs is imported: `<data>/kits/<name>/`, one WAV per sampled voice and a
`kit.json` naming them and recording each voice's group, so a kit can be copied, edited by hand and handed to someone
else. A kit whose samples will not read
still loads: the voices that failed are silent and the status line names the file to replace. `kits/CREDITS.md` in the
repository records where every fetched sample in the factory kits came from and that the fetched samples are all CC0, and
that `Oddity`'s voices are self-authored original synthesis synthesised by `src/oddity_kit.rs` and written by
`examples/oddity_kit.rs`, and that `Forro`'s voices are self-authored original synthesis synthesised by `src/forro_kit.rs`
and written by `examples/forro_samples.rs`, not recordings.

## The demos, as drums

`BANKS` is the same browser the 303 opens ([`12-songs-and-demos`](12-songs-and-demos.md)), with the same seventeen demo names
under the `DEMOS` chip — **Slow Acid**, **Hard Techno Acid**, **Blues**, **Rock**, **Funk**, **Acid Jazz**, **Fast Acid**,
**Feeling Love**, **Stay**, **Bookem**, **Tabla Trance**, **Italo Rave**, **Canon in D**, **Bristol Rain**, **Velvet Soul**,
**Made to Love** and **Xote da Lua**. **All seventeen are full-rack arranged songs**, so every demo row loads its whole rack, effects, sixteen
one-bar patterns per device, timeline, automation and clip envelopes as an unsaved `New song` from a drum machine too,
replacing the session's machines and the drum machine with the song's own. A song's Drums device carries the grooves — for
the seven converted songs, its `A1` to `A8` are the original eight grooves — and loading over an unsaved session takes the
same two-click replace guard as loading a song. Pick any of the seventeen on
this face and press `PLAY` to hear the full arrangement with its drums.

## Learning a drum control

`LEARN` teaches the selected voice's seven dials (`DRUM ATTACK` … `DRUM TUNE`), the filter picker (`DRUM FILTER`),
`HIT`, the voice selector (`DRUM VOICE`), the voice mute (`DRUM VOICE MUTE`), and the `RANDOM` box's `SWAP` (the `SWAP`
toggle) and `RESET` (the `SWAP RESET` trigger). All of the voice controls follow the machine's selected
voice, and that selection is published per drum machine: a channel-routed controller can select and drive an unselected
machine's own voice without changing the face. The kit picker is a door and is not learnable. On the grid's voice labels a normal click selects the voice and `shift`-click
toggles its mute; while `LEARN` is choosing, a label click picks `DRUM VOICE` and a `shift`-click picks `DRUM VOICE MUTE`
instead. The grid's group button is not learnable, and a click on it while `LEARN` is choosing changes nothing. Grid cells
and step selection stay pattern edits and are not taught. A factory kit still copies itself under a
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

A note plays the voice rather than writing a step — `enter`, a click on a cell, a note-armed record pass, and a GM note
under `STEP` or `shift` are what write drum steps. With a `SWAP` mapping set, a note plays the mapped voice like every
other hit.

## What is not here

- **No notes from the keyboard.** No letter plays a note on a drum machine ([`15-keyboard`](15-keyboard.md)) — `h` strikes a
  voice, and nothing on the computer keyboard writes a pitch or a drum hit. `up`/`down` move between its
  voices and `left`/`right` between its steps; `enter` writes that voice into that step and `shift+enter` accents it, and no
  letter writes a note. `STEP` writes through MIDI: a GM drum note-on writes its voice's hit and its release walks while
  `STEP` is lit. A controller teaches the selected voice's controls above, and MIDI notes play the kit on the General
  MIDI percussion numbers in [the note map above](#the-midi-note-map).
- **No separate step row, and no `OCT` or scale.** The grid's columns are the steps, so the drum machine has no step row
  of its own, and its `PATTERN` box has no `OCT` selector: `GRID` spans the whole top row, with `COPY` and `PASTE` in the
  heading spares and `SHUFFLE`, `CLEAR` and `REVERSE` in the bottom row. Its `RANDOM` box has `REPEAT RANDOM` and `BARS` on
  top, `NOW`, `DENSITY` and `SWAP` below, and `RESET` in the heading column; there is no scale picker, no `KEY` toggle,
  no `FORCE NOW` and no `MONO`/`POLY` mode key, and the song key leaves its hits alone. The bottom action row is the same seven keys as every face, with `ROLL` greyed out.
- **No layering.** A second strike on the same voice retriggers it rather than stacking a second copy; grouping two
  voices such as the hats with the group button above is how a pair sounds like one.
