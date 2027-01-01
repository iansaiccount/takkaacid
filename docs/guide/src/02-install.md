# Installing and running

## What you need

On Linux, with a Rust toolchain:

| Needed | Why |
|---|---|
| Rust 1.85 or newer (the workspace is edition 2024) | builds it |
| `build-essential` and `pkg-config` | linking |
| `libasound2-dev` — the ALSA headers | the audio and MIDI libraries talk to ALSA directly |
| A Wayland or X11 session | the panel needs a surface to draw on |
| A working OpenGL 3.3+ or GLES driver | the panel is drawn on the GPU |
| `xdg-desktop-portal` **and a backend** (`-hyprland`, `-gtk`, …), plus a D-Bus session | `IMPORT` and `EXPORT` are the only file dialogs in the app, and they go through the portal. Without it those two buttons have no dialog to open; everything else works |
| PipeWire or ALSA for sound out | it has to play somewhere |

Only if you are working on **this book**, not on the instrument:

| Needed | Why |
|---|---|
| `mdbook` 0.4 or newer (this book is built with 0.5.4) | building the guide |
| `grim`, `slurp` and ImageMagick | regenerating its screenshots |

On Debian or Ubuntu the first three are one command; on Arch, another:

```bash
sudo apt install build-essential pkg-config libasound2-dev
sudo pacman -S base-devel alsa-lib
```

## Build and run

From the repository root:

```bash
cd rust
cargo run --release -p acid-app --bin takka-acid
```

The binary lands at `rust/target/release/takka-acid` afterwards, so you can start it without cargo.

## Where it keeps things

The session and your songs live in `$XDG_DATA_HOME/takka-acid`, or `~/.local/share/takka-acid` when `XDG_DATA_HOME` is
not set. What is in there:

- `state.json` — the session: **every machine in the rack**, its patterns, patch, kit's name and shuffle, plus the song's
  key, the rack's
  tempo, the switches in settings, your MIDI choice and the rack's performance map (active template layers or `CUSTOM`, note
  focus, each layer's port match and resolved bindings).
- `songs/` — one file per song you have named.
- `banks/` — one file per pattern bank you have saved.
- `racks/` — one file per rack you have saved: the machines, their patches and their banks, with no tempo and no song name.
- `kits/` — one folder per kit you have made or imported, each holding a `kit.json` and one WAV per sampled voice. The
  factory kits are inside the app, so they have no folder here, and the folder appears the first time you save a session
  that plays an edited or imported one ([`22-the-drum-machine`](22-the-drum-machine.md)).
- `patches/` — two device-kind folders, `patches/SAMPLER/` and `patches/POLYSAMPLER/`, each holding one folder per
  patch of your own, `<PATCH>/`, with its `patch.json` and a WAV per zone. A patch belongs to the kind that made it; the
  patch card lists the names from both kind folders, and picking or editing a patch the other kind made copies its whole
  folder into this kind's folder first, so edits, renames and deletes stay in that kind's copy. Imports are raw; a file
  already in the folder or identical audio is reused instead of copied beside, and the edit card's `NORM STD` /
  `NORM MAX` keys rewrite the selected zone's WAV in place ([`26-the-sampler`](26-the-sampler.md)). Old flat patch folders
  are migrated into both kind folders the first time the app runs.
- `sounds/` — one folder per RE-PLAYER sample, `<NAME>/`, holding its `<NAME>.wav`: the whole imported file, raw. An old
  flat `<data>/sounds/<NAME>.wav` moves into its folder the first time it is loaded or imported, an identical re-import reuses
  the same name and folder, and the sample card's `NORM STD` / `NORM MAX` keys rewrite that WAV in place, with no copy
  ([`35-the-re-player`](35-the-re-player.md)).
- `breaks/` — the `CHOPPER`'s imported breaks, one `<name>.wav` per break: the whole file decoded to mono,
  normalised to a peak of `0.89`. A taken name lands beside as `<name>-2`, an identical re-import reuses the name in place,
  and the bundled factory breaks need no folder ([`36-the-chopper`](36-the-chopper.md)).
- `ceazy/` — the `CEAZY`'s imported user banks, one `<name>.json` per bank: named after the imported `.syx` file and
  landing beside a taken name as `<name> 2`; the bundled `TakkaCeazy` and SynthLib banks live inside the app
  ([`37-the-ceazy`](37-the-ceazy.md)).
- `corgy/` — the `CORGY`'s imported user banks, one `<name>.json` per bank: named after the imported `.syx` file and
  landing beside a taken name as `<name> 2`; the self-authored `TakkaCorgy` bank lives inside the app
  ([`38-the-corgy`](38-the-corgy.md)).
- `vocoder/` — the vocoder's sample store, flat: one file per sample, reused in place when a file already there is
  imported again ([`33-the-vocoder`](33-the-vocoder.md)).

The sample browser has no normalise key on any door: importing is raw, `NEW PATCH FROM A SAMPLE` opens the new patch's
edit card and `+ ADD A ZONE` returns to it, and the RE-PLAYER's `LOAD` reopens the sample card (the CHOPPER's break
`LOAD` reopens the break card). Normalisation is the
explicit in-place `NORM STD` / `NORM MAX` action in those two cards.
Point `TAKKA_ACID_DATA_DIR` at another directory to keep a separate rig, or to experiment without touching the real one:

```bash
TAKKA_ACID_DATA_DIR=/tmp/acid-test cargo run --release -p acid-app --bin takka-acid
```

Saving is **manual by default**: nothing is written to `state.json` or a song until you press `SAVE`, and quitting
with unsaved changes asks whether to save, discard or cancel — cancel returns to the song without closing. Autosave is a switch in the settings card for players who want
it; while it is off an unsaved session keeps a separate crash-recovery snapshot, offered after a crash on the next
launch. [`12-songs-and-demos`](12-songs-and-demos.md) explains exactly what a save does to a name.

## One flag worth knowing

```bash
takka-acid --midi-map
```

`--midi-map` prints a table of every MIDI note number, the note the app makes of it, and the frequency it plays, then
exits — no window, no audio device. When a controller plays the wrong octave, or a key seems dead, this is the fastest
way to find out whether the app or the keyboard is wrong. [`17-trouble`](17-trouble.md) comes back to it.
