# takka-acid

A groove box with five kinds of machine, written in Rust: a TB-303-style acid bass synth, a sampler controlled by
303-style step patterns, a polyphonic sampler with a piano roll editor, and a drum machine with several classic factory kits
(808, 909 and Acoustic) — a real-time audio engine and an egui panel that looks like the machine it is named after.

## How it was built

This instrument was written end to end by a coding agent — **pi**, running the **`deepseek-flash`** model — against a
one-page prompt, and the whole `plans/` directory it produced is in this repository (see [Plans](#plans-the-evolution-of-the-product)).
The agent's tooling is worth naming because it shaped the code: **pi-lens** (LSP navigation and diagnostics, plus
tree-sitter/ast-grep rules), **pi-lean-ctx** (a token-compressing read/shell cache), **pi-subagents** (fresh-context
review agents), **pi-web-access** (source lookup), **pi-hashline-edit-pro** (anchored edits), **pi-clear** and
**pi-extension-no-timeout**, with a small local **pi-retry** extension. Every round of work ended with the same three
gates: `cargo test --workspace`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.

## What it is

An acid device is one voice and one line at a time, with the knobs that make the sound: the oscillator's wave, the filter's cutoff
and resonance, the envelope's decay, and how much the accent pushes through. It is the box that plays one line well — and one
window holds up to eight devices from five kinds: the **acid device**, a **drum machine**, a **sampler**, a **polyphonic sampler** and an **FM synth**
([the drum machine](docs/guide/src/22-the-drum-machine.md),
[the sampler](docs/guide/src/26-the-sampler.md),
[the polyphonic sampler](docs/guide/src/27-the-poly-sampler.md)).

- **Engine** (`rust/crates/acid-core`, no UI, no allocation in the audio callback): saw, square, sine and triangle
  oscillator; a resonant ladder low-pass filter; an envelope with accent-modulated decay; glide/slide; a soft limiter and
  a drive stage; 40–300 BPM with swing.
- **Panel** (`rust/crates/acid-app`, egui/eframe): painted to look like a 303 — silkscreen legends, lit keys, a chasing
  step row — with the seven tone knobs, a performance row, and a transport row.
- **Drums** (`rust/crates/acid-core::drums`, with the kits in `acid-app`): sixteen sample voices per machine, each with its own
  envelope and a three-way filter; a kit is a folder of WAVs, and three ship in the binary.

## The drum machine

The second kind of device is a **drum machine**: sixteen sample voices against the same pattern grids (`1/16`, `1/32` and `1/8T`), with its own kit and its
own grid. Add one with the strip's `+` → `DRUMS`. The whole of it is
[`docs/guide/src/22-the-drum-machine.md`](docs/guide/src/22-the-drum-machine.md); this is the summary.

- **The grid is the editor.** One row per voice — `KICK`, `SNR`, `RIM`, `CLAP`, `CHH`, `OHH`, `LOT`, `MID`, `HTOM`, `CRS`,
  `RDE`, `CWB`, `LCO`, `HCO`, `CLV`, `SHK` — and one cell per step, with the beat framed according to the pattern's grid — every fourth at `1/16`, every eighth at `1/32`, every third at `1/8T` — so the beat is findable without
  counting squares. A click strikes that voice on that step, a `SHIFT`-click accents it (louder and brighter), a click on a
  struck cell takes it off, and a `SHIFT`-click on an accented cell takes the accent off. Clicking a row's **label** selects the
  voice — its plate lights, its row carries a faint band and its name is printed over the dials — and `SHIFT`-clicking the
  label **mutes** the row: dim, with its accents gone, so a muted voice can still be found and unmuted by eye.
- **The dials are the selected voice's**, in the 303's own seven slots: `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`, `CUT OFF`,
  `RESONANCE`, `TUNE`. Beside them sit a three-way **`LP | BP | HP`** filter key, the **device's** `SHUFFLE` (not one of the
  voice's dials: it swings the drums the way the 303's swings a bass line), and **`HIT`**, which plays the selected voice,
  stopped or running, so a kit can be tuned without writing anything into the bar. `LEARN` teaches the selected voice's
  seven dials, the filter key, `HIT`, the voice selector and the voice mute, all following that machine's selected voice.
- **The keyboard.** `up` / `down` walk the selected voice; `left` / `right` move the selected step, a lit column across the
  sixteen rows; `enter` writes the selected voice into that step, silently, and a second `enter` takes it off; `shift+enter` is
  the accent gesture. The selection stays where it is after a write, because a step here holds sixteen voices and a hand writes
  several before moving on. `h` is `HIT`'s key, `l` / `b` / `p` pick the filter's sides; the letter that presses a control is
  underlined on it, and every control in the dial row explains itself on hover.
- **A voice's sound is a kit.** Three ship under `FACTORY` — `808`, `909` and `Acoustic` — each read-only: editing one copies it
  under a free name. `MY KITS` starts empty and holds your own; a kit is a folder of WAVs plus a `kit.json` under
  `$XDG_DATA_HOME/takka-acid/kits/<name>/`, written when an edited kit is saved or a folder of WAVs is imported, so a kit can be
  copied, edited by hand and handed on. The face prints `KIT <name>` above the dials and the device card's `KIT` row opens the
  browser. `rust/crates/acid-app/kits/CREDITS.md` records where every sample came from (all CC0).
- **Drum banks.** On a drum device, `BANKS` loads that demo's **drum bank** instead of a song: eight grooves into `A1`…`A8`, at
  the demo's shuffle and the tempo the session already has, with this machine's kit and the session's name left alone. A drum
  bank is patterns, not a song.
- **Its own transpose.** The transport row's `TRANS -` / `TRANS +` move **the device on the panel** — the readout between them is
  that device's and a second machine keeps its own — so one drum machine can be a semitone up while the 303 beside it is not.
- **What it does not do yet.** No letter plays a note on a drum device; a MIDI note on its channel strikes a voice — on the
  sixteen **General MIDI percussion** numbers
  ([`docs/guide/src/22-the-drum-machine.md`](docs/guide/src/22-the-drum-machine.md) has the table) — but does not edit the grid
  on its own (a note-armed record pass writes the step), while a controller can
  teach the selected voice's dials, filter, `HIT`, voice selector and voice mute. A second strike on the same voice retriggers
  it rather than layering a second copy.

## The sampler

The third kind of device is a **sampler**: a pitched, ten-voice machine that plays recordings through the 303's tone section.
Add one with the strip's `+` → `SAMPLER`. The whole of it is
[`docs/guide/src/26-the-sampler.md`](docs/guide/src/26-the-sampler.md); this is the summary.

- **Patches and your own samples.** Sixteen factory patches ship in the binary; `NEW PATCH FROM A SAMPLE` imports a WAV, MP3,
  FLAC, OGG or M4A as a patch of your own, measures its root, maps it into key zones and keeps the whole recording for the trim edit card. A
  held recording gets a sustain loop; `SAVE` writes the patch folder (document plus WAVs).
- **The dials and amp envelope.** The 303's six tone knobs — `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` — shape the
  recording, and the seventh is `ZONE`, which picks a fallback zone for a key outside the patch's map. The amp-envelope box
  beneath them (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`) sits first in one row of three effect-style boxes under the tone dials (`ADSR`, `LFO1`, `LFO2`), shapes every note's level and is saved with the device.
- **Two LFOs.** Effect-style `LFO1` and `LFO2` boxes beside `ADSR` in that row, each with its title inside the box, its shape and destination keys stacked at the right, and `SHAPE` (`SINE`, `TRI`, `SQR`, `SAW`), `DEST`, `RATE`, `DEPTH` and `RETRIG`; the patch select sits in the open middle of the shared performance row. Destinations include
  `PITCH`, `CUTOFF`, `AMP`, `PAN`, `RESO`, `ENV MOD`, `DECAY`, plus LFO 1's `LFO 2` rate route; `RETRIG` restarts the phase
  every 1–64 clock steps or stays `OFF` to run free.
- **The pattern and keys.** The sampler plays the same `Pattern` and `1/16`, `1/32` and `1/8T` grids as the acid; drag a lit
  step sideways for a whole-cell note length, `SLIDE` bends the recording's speed, and the performance row, copy/paste, banks
  and demos work as they do on the 303. A MIDI controller plays its chords; the computer keyboard plays one note at a time.
- **Voices and patch editing.** Ten voices steal the quietest (the oldest on a tie). The pencil on a patch of your own opens an
  edit card for renaming, zones, key ranges, roots, levels, sustain loops and trim; edits are a draft played live until `SAVE`.

## The polyphonic sampler

The fourth kind of device is a **polyphonic sampler**: the sampler's sound, patches, dials and two LFOs, with a **piano roll
editor** in place of the single-note step row. Add one with the strip's `+` → `POLYSAMPLER`. The whole of it is
[`docs/guide/src/27-the-poly-sampler.md`](docs/guide/src/27-the-poly-sampler.md); this is the summary.

- **The roll is the editor.** `ROLL` (or clicking the mini preview) swaps the middle bands for a two-octave pitch view of the
  whole bar: click an empty cell to add a note, drag to move it by whole cells and semitones, drag its right edge to resize in
  whole cells, Shift-click for accent, double-click to delete, wheel to scroll the pitch window, and `Ctrl+Z` undoes edits while
  the roll stays open.
- **Chords and lengths.** Every note starts on a step and has a pitch, whole-cell length, velocity and accent; up to ten voices
  sound together from the same pool, overlapping notes and chords hold while others start, and notes outside the bar are held
  rather than lost when the pattern narrows to another grid (`1/16`, `1/32`, `1/8T`).
- **Everything else is the sampler's.** The same six tone dials, amp-envelope row, `ZONE`, **2 LFOs** (including LFO 1's `LFO 2` rate route),
  patch box and edit card, performance row, mixer strip and effects; copy/paste carries whole-cell notes with the pattern, and
  a pattern without notes is converted from steps when pasted onto a `POLYSAMPLER`.

## The FM machine

A fifth kind of device is an **`FM`** machine ([the FM machine](docs/guide/src/28-the-fm-machine.md)): a six-operator,
thirty-two-algorithm DX7-voice-compatible FM synth with nine banks: the self-authored `TakkaAcid` bank first, then eight
CC0-licensed Yamaha DX7 factory ROM banks (`Master (EU/JP)`, `Keyboard & Plucked`, `Orchestral & Percussive`,
`Synth, Complex & Effects`, their `(2)` duplicates, and `Master (US)`), all sourced via
[Yamaha Black Boxes](https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/). `ALGO` sits in the seventh knob
cell, an effect-style `ADSR` amp-envelope box (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`) launches neutral so the DX7 operator envelopes keep their
sound until `ATTACK`, `SUSTAIN` or `RELEASE` moves, DX7 SysEx import adds user banks after those nine, and the piano roll and sampler's tone stage are shared.

## Up to eight machines

The window holds up to eight devices. Each one is a whole machine — its own pattern bank, its own shuffle, its own MIDI inputs
and its own name — and a strip above the panel is the whole rack: two rows of four slots, filled in order with a cell per
device — its name and its play lamp, the cell the panel is showing outlined, an `S` key for that device's solo and an `M` key
for its mute at the right end of each — the remaining slots reading `EMPTY SLOT` and opening the picker on a click, and a `+`
at the far right that adds one.

- **Adding, picking, muting, soloing.** The strip's `+` opens a picker of the five kinds a device can be — `ACID`, `DRUMS`
  ([the drum machine](docs/guide/src/22-the-drum-machine.md)), `SAMPLER`
  ([the sampler](docs/guide/src/26-the-sampler.md)), `POLYSAMPLER`
  ([the polyphonic sampler](docs/guide/src/27-the-poly-sampler.md)) and `FM`
  ([the FM machine](docs/guide/src/28-the-fm-machine.md)) — and every
  row of it is greyed once the rack holds eight. Click a cell, or press `Ctrl+1` to `Ctrl+8`, to put that device on the
  panel. The `M` at a cell's right end mutes that device without stopping it — a 10 ms fade, not a cut — so a device that
  was running mutes late and unmutes back in time. The `S` beside it solos that device — the same switch as its mixer strip's `SOLO`.
- **One card per device.** `F3` opens the card for the device on the panel: its name, whether it plays what it hears or only
  answers controllers, which ports it hears and on which channel, its mute, its removal (`REMOVE` asks twice), and the theme
  it wears — one of twenty-two, from the list its `COLOUR` row opens.
- **One transport, one clock.** The deck's `PLAY` / `PAUSE` / `STOP` and the tempo belong to the rack and every device follows
  them; a device added
  while the transport is running waits for the bar line and comes in with everyone at the top of it, rather than starting on
  whatever step the rack happens to be on. Swing and the performance
  row are per device.
- **One rack-level performance map** (one or more of seven shipped controller templates can be active together) drives the focused machine, effect,
  mixer, transport and selection; the `MAPPINGS` browser splits bindings into device, pattern, mixer and transport
  sections, shows each binding's controller source and edits it without typing, and `NOTE FOCUS`
  routes a matching controller's notes to the focused machine. Each device still has its own ports and channel for ordinary
  notes when `NOTE FOCUS` is off.
- **What a restart keeps, and what it forgets.** Every machine's kind, name, colour, ports, channel, patterns, patch, kit, swing,
  place in the mix and **mute**, plus the rack's performance map, are written with the session and with a named song, so a
  restart brings them back. A restart forgets the performance state: each device's `REVERSE` direction and `TRANS` transpose,
  and which device was on the panel. A **rack recall** deliberately starts every machine unmuted, running forwards and in tune
  ([`18-a-rack-of-devices`](docs/guide/src/18-a-rack-of-devices.md)).

## Features

**The pattern.** 64 patterns in eight banks of eight (`A1`…`H8`), each one bar on a **`1/16`**, **`1/32`** or **`1/8T`**
grid — 16 sixteenths, 32 thirty-seconds or 12 eighth-note triplets, all the same bar length. The grid is part of the pattern
and is saved, copied and banked with it; a narrower grid holds steps outside the bar rather than deleting them. Each step holds
a note, an octave, a velocity, an accent and a slide; the samplers also keep notes with whole-cell lengths. `Ctrl+C` copies the
pattern on the panel and `Ctrl+V` pastes it — into another slot, another device's pattern, or another window of the app, because
the clipboard is text ([pattern grids](docs/guide/src/23-pattern-grids.md)).

**The sound.** Seven tone knobs — waveform, tuning, cutoff, resonance, envelope mod, decay, accent — plus a volume knob.
Every one of them can be taught to a MIDI controller.

**The drums.** A second kind of device: sixteen sample voices, a kit behind each, a per-voice envelope and a three-way filter,
and the same step sequencer, transport and themes as the acid device
([the drum machine](#the-drum-machine), above).

**The sampler.** A third kind of device: a pitched, ten-voice machine that plays recordings through the 303's tone section.
Sixteen factory patches plus your own samples (WAV, MP3, FLAC, OGG, M4A) with measured roots, key zones, sustain loops and a trim editor;
`ZONE`, whole-cell note lengths, and **2 LFOs** per machine — four shapes, destinations including `PITCH`, `CUTOFF`, `AMP`,
`PAN`, `RESO`, `ENV MOD`, `DECAY` and LFO 1's `LFO 2` rate route, plus depth and a 1–64-step `RETRIG`
([the sampler](docs/guide/src/26-the-sampler.md)).

**The polyphonic sampler.** A fourth kind of device: the sampler's sound and controls with a **piano roll editor** in place of the single-note step
row: a two-octave view with chords, whole-cell notes, drag move/resize, accent and velocity, undo while open, a mini preview
and notes held across narrower grids ([the polyphonic sampler](docs/guide/src/27-the-poly-sampler.md)).

**The mixer.** `MIX` (or `Tab`) swaps the knobs and the step keys for a console: a strip per machine with its `VOLUME` as a
fader, `PAN`, a meter, `SOLO` and `MUTE`, track and global sends into effect slots, a master fader before the ceiling, and per-strip
and master EQ. A console at defaults sounds exactly like the instrument did without it
([the mixer](docs/guide/src/24-the-mixer.md)).

**The effects.** Two effect slots per track and two shared slots for the rack, each holding one of fourteen kinds — reverb,
tempo-synced delay, chorus, drive, phaser, crush, a sidechainable compressor, the beat-synced pump, a guitar amp, the vocoder
and the simplified robot voice, plus three MIDI effects for pitched tracks (MIDI delay, chord generator and arpeggiator) —
with `SEND` or `INSERT` routing and an EQ per strip and on the master ([the effects](docs/guide/src/25-the-effects.md),
[the robot voice](docs/guide/src/34-the-robot-voice.md)).

**The performance row.** Transpose an octave either way, clear the pattern, turn the `SHUFFLE` knob in the left cluster, or
roll a randomised acid line with `RANDOM` and the density and scale dials at the right.

**Transport.** Run/stop, tempo in 40–300 BPM, swing, and a step LED that chases the audio rather than the wall clock.

**MIDI.** Which ports are open is the settings card's; which of them a device hears, and on what channel, is on that
device's card; notes with velocity; one rack-level performance map teachable on every knob, mixer strip, effect band,
transport and selection control (with pickup on the dials and a pattern selector that waits for the bar); seven shipped
controller templates from `E-MU Xboard25` to the two APC40 generations and the Kontrol F1
([the templates](docs/guide/src/29-performance-templates.md)); a `NOTE FOCUS` keyboard mode that plays the selected machine;
and an external clock for the tempo. The sampler's, polysampler's and FM machine's `ZONE`/`ALGO`, LFOs and amp-envelope dials, and the drum voice controls are all learnable too.

**Keeping your work.** A session file and a library of named songs, pattern banks and racks, with a browser to save, copy,
import, export, load and delete them.

## Installation

**Prebuilt binaries.** Linux, Windows and macOS builds are attached to every `v*` tag on the
[Releases page](https://github.com/iansaiccount/takkaacid/releases). The rest of this section
is for building from source.

**What you need.** Everything the app actually asks for, including the parts this list used to miss:

| Needed | Why |
|---|---|
| Rust 1.85 or newer (workspace edition 2024; the repo pins 1.99.1 in `rust-toolchain.toml`) | builds it |
| A C++ compiler (part of `build-essential`) | builds the `cc` shim around the vendored Signalsmith Stretch headers behind the CHOPPER's offline `HI-Q` `STRETCH` (the pitched sample players' `HI-Q` is pure Rust) |
| `build-essential` and `pkg-config` | linking |
| `libasound2-dev` (the ALSA headers) | the audio and MIDI crates talk to ALSA directly |
| A Wayland or X11 session | egui needs a surface to draw on |
| A working OpenGL 3.3+ or GLES driver | the panel is drawn on the GPU |
| `xdg-desktop-portal` **and a backend** (`-hyprland`, `-gtk`, …), plus a D-Bus session | `IMPORT` and `EXPORT` are the only file dialogs, and `rfd` is built with `xdg-portal` |
| PipeWire or ALSA for audio out | `cpal`'s default host |
| `mdbook` 0.4 or newer (built with 0.5.4) | building the player's guide only |
| `grim`, `slurp` and ImageMagick | regenerating the guide's screenshots only |

On Debian or Ubuntu the packages in the second and third rows are one command; on Arch, another:

```bash
sudo apt install build-essential pkg-config libasound2-dev
sudo pacman -S base-devel alsa-lib
```

**Build and run** from the repository root:

```bash
cd rust
cargo run --release -p acid-app --bin takka-acid
```

The binary is `rust/target/release/takka-acid` afterwards, so you can run it without cargo.

**Where it keeps things.** The session and your songs live in `$XDG_DATA_HOME/takka-acid`, or `~/.local/share/takka-acid`
when `XDG_DATA_HOME` is unset. Point `TAKKA_ACID_DATA_DIR` somewhere else to keep a separate rig or to test.

**One flag worth knowing.** `takka-acid --midi-map` prints what the app makes of every note from 21 to 108 without opening a
window or an audio device — the fastest way to answer "is it my keyboard or the app?". The app picks its MIDI input
from the settings card, remembering the choice.

**Working on it.** Every change is gated by:

```bash
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

`EAR_TESTING.md` explains the other half of testing: the suite pins RMS, peak, brightness and timing, but whether it sounds
like acid is a judgement only your ears make — including how to render the voice to WAVs and A/B them.

## The player's guide

Playing the instrument — installing it, the face, the knobs, writing a line, songs, MIDI, performance templates, and what
to do when it makes no sound — is `docs/guide`, an mdBook with screenshots of the real panel,
published at <https://iansaiccount.github.io/takkaacid/>. `mdbook serve docs/guide` reads it in a browser,
`mdbook build docs/guide` writes the site into `docs/guide/book/`, and `bash docs/guide/check.sh` is its test: the book
builds, every page is reachable from the table of contents, every image and every cross-reference points at something that
exists, and the facts that must not drift are still in it.

## Where it started: `Prompt.txt`

The project began with a five-line brief, kept verbatim in [`Prompt.txt`](Prompt.txt). It asked for a plan, in markdown, for
a Roland TB-303 clone in Rust called *takka-acid-rust*, broken into logical major steps with a file per step — ten or more
of them — with the code under `rust/` and the plans under `plans/`, and "a great user interface … a black and yellow version
of the traditional TB-303 design". Everything else in this repository — every feature, every plan, every test — grew out of
that one prompt.

## Plans: the evolution of the product

`plans/` is not documentation written after the fact: it is the record of how the instrument was built. Each round of work
has a numbered plan, from `00-main-plan.md` (the original breakdown) through the engine, the panel, the sequencer, MIDI,
persistence and the polish rounds, to the drum machine, sampler, poly sampler and LFO rounds (`plans/phase 1/` onward, where
the numbering restarts with each phase).

Every plan has the same shape, and reading two or three of them in order shows the product changing:

- **What is wrong today** — the problem in the user's terms, with the code that causes it named.
- **The design** — the shape of the fix, including the types and signatures that decide it.
- **The tests that make it safe** — the table of tests, what each one pins, and the mutation checks that proved the tests
  can fail.
- **Task list** — the work in commit-sized pieces, each ending green.
- **Non-goals** — what the round deliberately does not do.
- **`## Progress`** — filled in as the work happened: what landed, which test proved it, and the *rulings* the
  implementer made where the plan was silent, each with what it costs if wrong. That section is how a later session (or a
  human) resumes without re-deriving decisions.

The plans are included on purpose: they are the audit trail of an agent-built product. They show the mistakes (a knob
catalogue that had to be centralised after six copies drifted, a MIDI map whose array length panicked), the reviews that
caught what the tests missed, and the rulings that were taken instead of guessed at. `plans/notes` holds the scratch notes
that fed them.

## Repository layout

```
plans/                 one plan per round, numbered, with their progress sections
Prompt.txt             the original brief
EAR_TESTING.md         how to judge the sound by ear, and render WAVs to compare
rust/
  crates/acid-core/    the engine: oscillator, filter, envelope, sequencer, patterns, bank, drums, sampler
  crates/acid-app/     the panel, shared state, MIDI, persistence, the binary
  crates/acid-app/tests/   the live tests: they drive real egui frames
AGENTS.md              the conventions the codebase is held to
docs/                  design notes and review material
  guide/               the player's guide (mdBook): its pages, screenshots and check.sh
```

## Licence

[MIT](LICENSE).

One dependency is licensed differently and is worth naming here: the sampler's compressed-file door is
[`symphonia`](https://github.com/pdeljanov/Symphonia), which is **MPL-2.0**. This build turns on its `mp3`, `flac` and `id3v2`
support and nothing else. The factory kits' recordings have their own page,
[`rust/crates/acid-app/kits/CREDITS.md`](rust/crates/acid-app/kits/CREDITS.md), because a sample's provenance is a different
question from a library's licence. The eight bundled DX7 factory banks are CC0 1.0 Universal (public domain dedication)
data credited to Yamaha Black Boxes; their source URLs, headings and SHA-256 values are in
[`rust/crates/acid-app/fm_banks/CREDITS.md`](rust/crates/acid-app/fm_banks/CREDITS.md).

Two vendored header-only C++ libraries are MIT-licensed like the rest of the project: [Signalsmith
Stretch](https://github.com/Signalsmith-Audio/signalsmith-stretch) (the CHOPPER's pitch-preserving `STRETCH`) and the
Signalsmith Linear headers it builds on. Their headers and MIT licence files live under
[`rust/crates/acid-core/third_party/signalsmith/`](rust/crates/acid-core/third_party/signalsmith/)
(`LICENSE-stretch.txt` and `signalsmith-linear/LICENSE-linear.txt`); the small C++ shim that wraps Stretch is compiled by
`cc`, so a C++ compiler is required to build from source.

The pitched sample players' `HI-Q` spectral `STRETCH` engine is
[`audio-stretch`](https://github.com/neodsp/audio-stretch) 0.1.0, an **MIT**-licensed pure-Rust port of Signalsmith
Stretch 1.3.2. Its FFT comes from `rustfft` (MIT OR Apache-2.0) and the `num-complex` and `num-traits` crates (MIT OR
Apache-2.0); every one is compatible with the project's licence, and no C++ runs on that path. The C++ shim stays for the
CHOPPER's offline `HI-Q` rendering.

## Credits

The twenty-one themes besides the instrument's own black are built from the palettes published on the music colour palette
page at <https://www.media.io/color-palette/music-color-palette.html>. Those palettes are that page's work; the derivation,
the mixed faces and anything that reads badly are this project's. What a theme is, and how the list chooses one, is in
[`docs/guide/src/19-a-devices-card.md`](docs/guide/src/19-a-devices-card.md).

## Demo songs and saving

Seven demos ship inside the binary — **Slow Acid**, **Hard Techno Acid**, **Blues**, **Rock**, **Funk**, **Acid Jazz** (on
the `1/8T` triplet grid) and **Fast Acid** (on the `1/32` grid) — each a patch and a bank of eight variations of its line. They are read-only, and picking one loads it as a new song called "New song",
unsaved. Saving is manual by default: `SAVE` writes, and the name is amber while the session is unsaved and plain silk once it
is on disk; a name that has changed writes a new file rather than moving the old one.

The whole of it — the card, its buttons, and exactly what a save does to a name — is
[`docs/guide/src/12-songs-and-demos.md`](docs/guide/src/12-songs-and-demos.md).
