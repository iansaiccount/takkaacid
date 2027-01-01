# The re-player

![The RE-PLAYER's face on a first run: NO SAMPLE, REPITCH, RESTART and LIVE lit, STRETCH dark, and START in the seventh tone cell](img/re-player-face.png)

An eighth kind of device: **`RE-PLAYER`** is one monophonic voice over one long sample. Add one with `+` on the strip and
pick `RE-PLAYER` ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it arrives as `RE-PLAYER n` with no sample loaded at
all, so it is silent and its sample heading reads `NO SAMPLE` until you load a file with the sample card's `LOAD`. It has no
zones, no patch folders and no factory samples: one recording, played whole, through the 303's tone stage, the `ADSR` amp
envelope, both LFOs and the shared `ROLL` piano roll.

The sampler ([`26-the-sampler`](26-the-sampler.md)) and the PolySampler ([`27-the-poly-sampler`](27-the-poly-sampler.md))
are the patch-and-zone machines; `RE-PLAYER` is the player for a single long recording.

## The face

The first six cells of the tone row are the 303's dials — `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and
`ACCENT` — and the seventh is `START`. Beneath them sit the three effect-style boxes (`ADSR`, `LFO1` and `LFO2`) with the
sampler's captions, including the LFO dials' `RETRIG`; each LFO box has its shape and destination keys on the left under the
heading, `RATE`, `DEPTH` and `RETRIG` across the middle, and an `ON`/`OFF` switch on the right (`ON` lit at launch; off
gives zero modulation while its phase keeps running, and it is saved with the device, old sessions opening it `ON`). Below the
mini preview is the shared three-box performance row ([`10-performance-row`](10-performance-row.md)): `DEVICE` on the left,
`PATTERN` in the middle and `RANDOM` at the right. The `DEVICE` box's top row holds the sample heading at the left and the
`TR` transpose selector at the right; its bottom row holds the `REPITCH`, `RESTART`, `STRETCH` and `QUALITY` keys in equal
cells; `REPITCH` and `RESTART` are lit at launch, `STRETCH` starts dark reading `TAPE` and `QUALITY` is `LIVE` lit. The
`PATTERN` box holds `COPY` and `PASTE` in its heading spares, the `GRID` and `OCT` selectors on top, and `SHUFFLE`, `CLEAR`
and `REVERSE` in its bottom row. At the right is the
bordered `RANDOM` box, one LFO box wide and two LFO boxes high: `REPEAT RANDOM` and `BARS` in its top row, `NOW`,
`DENSITY` and the `SCALE` picker in its bottom row, the per-device `KEY` toggle at the bottom-left under the heading and
the per-device `MONO`/`POLY` mode key immediately right of
`KEY` (`POLY` unlit at launch, `MONO` lit; learnable as the device-scoped `ROLL MODE` toggle); while `KEY` is on with a
song key set, `FORCE NOW` stands in the `SCALE` cell. Each device keeps its own `DENSITY`, `SCALE`, mode and
`KEY`; `NOW` and `REPEAT RANDOM` write a chord progression in `POLY` (2 chords below 1/3, 4 below 2/3, then 8 up to the
grid size at 100%) or a single-note lead line in `MONO` (one note per cell at most, in C2–B3), leaving the step half and
notes held past a narrower bar alone — or draw from the song key while `KEY` is on. `ROLL` in the bottom action row opens the roll, exactly as on the
other rolled faces; the mixer strip, effects, MIDI effects, pattern, bank and song all work as they do on a pitched track.

## One voice, one sample

The machine is **monophonic**: there is one voice, and a new note takes it, so the newest note wins. Keyboard notes and roll
notes share that one voice, and a note release only closes the voice its own key or note still holds. There is no loop: the
played region runs from `START` to the end of the sample, and the sample stops at its own end.

`START` is in seconds: it sets where in the sample playback begins and is clamped to the sample's duration. It appears as
the seventh tone dial (its tip shows the seconds) and in the sample card as a `START` seconds field and a draggable line on
the waveform. It applies to the next note; changing it does not move a note that is already sounding. With no sample loaded
the dial is dimmed and the card's field reads `0.000` and cannot be edited.

## `REPITCH`, `RESTART`, `STRETCH` and `QUALITY`

**`REPITCH` defaults on**: C3 (MIDI 48) plays the sample at its native speed, and each semitone above or below changes its
speed, an octave up at C4. With `REPITCH` off, every key plays the sample at its native speed, though it still passes
through the tone filter, so cutoff, resonance and the filter envelope remain audible. The per-device `TR`
transpose selector shifts playback pitch in both modes,
and the tone `TUNING` dial does as it does on every sampler. With `REPITCH`
on and `STRETCH` on, these keyboard changes set pitch only and leave duration to the session tempo (below).

**`RESTART` defaults on**: every new note starts again at `START` and restarts the amp and filter envelopes. With `RESTART`
off, a new note while the voice is still held and the sample is still advancing keeps its read position, retunes when
`REPITCH` is on and restarts the amp and filter envelopes. If the voice is idle, already released (a release tail does not count), or its sample has reached the end, the note starts at `START` as usual.

**`STRETCH` starts off**, reading `TAPE`; clicking it toggles it (the key reads `STRETCH` and is lit when it is on) and
marks the session unsaved. With `STRETCH` off the machine plays like a tape: the keyboard's pitch and the sample's playback speed move together, and the
session tempo does not alter the sample's read rate.

With **`STRETCH` on**, pitch and duration are independent. The duration follows the session tempo relative to the default
`130` BPM — output length is the played region's span divided by `bpm / 130` — so a 1/16th sample at `130` BPM stays a
1/16th at every tempo, and a tempo change while the note sounds adjusts its duration at the same pitch instead of
repitching it. The keyboard (when `REPITCH` is on), `TUNING`, `TRANS`, glide and the pitch LFO set pitch without changing
the duration. `STRETCH` is sampled at note-on: a sounding note keeps the mode it was struck with until the next note. It is
saved with the session, and a session written before the key existed opens with `STRETCH` off.

`STRETCH` and `REPITCH` are separate switches, and the four combinations sound like this:

| `REPITCH` | `STRETCH` | What you hear |
|---|---|---|
| on | off (launch default) | Chromatic tape: each key plays the sample faster or slower and higher or lower (C3 native, an octave up at C4); the session tempo is ignored. |
| off | off | Fixed tape: every key plays the recording at its native pitch and speed, whatever note triggers it; the tempo is ignored, while `TUNING` and `TRANS` still shift it like tape. |
| on | on | Keys change pitch only (an octave up at C4); duration follows the session tempo relative to `130` BPM. |
| off | on | Every key stays at the sample's native pitch; duration still follows the session tempo, while `TUNING` and `TRANS` still move pitch. |

`REPITCH` off + `STRETCH` on is the combination that holds the sample at its native pitch while the tempo drives
duration; `REPITCH` on + `STRETCH` off is the launch default, a chromatic tape where the keyboard and speed move together
and the tempo does nothing.

**`QUALITY`** is the fourth key in the `DEVICE` box's bottom row, right of `STRETCH`, and chooses how `STRETCH` stretches while
it is on. It launches on **`LIVE`** (lit) and clicking it toggles to **`HI-Q`** (dark) and back, marking the session
unsaved. It is saved with the session, and a session written before the key existed opens on `LIVE`. With `STRETCH`
off, both settings play the same tape path, and a note at exact identity (root key, `130` BPM, no modulation) sounds
essentially the same in either.

- **`LIVE`** (the launch default, lit) is the lighter engine in use: WSOLA granular stretch, in the audio callback.
- **`HI-Q`** (dark) runs a spectral stretch engine — a pure-Rust Signalsmith Stretch port — in the audio callback. It is
  cleaner on sustained tonal and chordal material under a pitch or tempo shift, and **the main benefit is for strings
  and pads**: held notes and loops, where `LIVE` can sound granular or add sidebands. On a harmonic-rich test signal
  under stretch, `HI-Q` measured about 8–11 dB lower sideband energy than `LIVE`; at identity the two are essentially
  the same. Short percussive one-shots may not benefit, because the spectral engine's 120 ms frame can soften or smear
  a transient.

**The performance hit.** `HI-Q` can cost more CPU than `LIVE`: it runs a spectral engine for the sounding voice. The spectral workspace is also reserved per sample-player voice for the life of the voice —
about 0.6 MB per voice — whether `LIVE` or `HI-Q` is selected, so `LIVE` does not save memory; it is only the lighter
choice in use. Use `LIVE` when light live playing matters, and `HI-Q` when the sound of sustained strings and pads
matters more than CPU.

`QUALITY` is sampled at note-on like `STRETCH`: a sounding note keeps the quality it was struck with, and a new note
uses the current setting. It is face-only and not MIDI-learnable — no `LEARN` target, no saved-target byte and no
controller-template entry. Only `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` have this `QUALITY` key; the CHOPPER's own
key works as it always did and `DRUMS` is unaffected.

## The sample card

The sample heading in the `DEVICE` box's top row prints the loaded sample's name; `NO SAMPLE` means nothing has ever been
loaded, and `MISSING` means a saved sample file could not be found or decoded (the machine keeps the silence and puts one
notice on the status line, and keeps the name so a later save remembers it). Click the heading to open the **sample card**:

- a min/max waveform of the whole sample, with a start line and a handle you drag to set `START` directly;
- the `START` seconds field: type a value and press Enter or leave the field; a value that is not a finite number from zero
  to the sample's duration is refused with the notice `that is not a time in seconds`;
- `LOAD`, which opens the sample browser (`CHOOSE A SAMPLE`) on the sounds store when there is one, else the data
  directory, else your home folder;
- `NORM STD` and `NORM MAX`, which rewrite the stored `<name>/<name>.wav` **in place** — the same path, rewritten
  atomically, with no new copy and no rename: `STD` peak-normalises the whole file to `0.89`, while `MAX` peak-normalises
  to `0.89` and then lifts a quiet body to an RMS of `0.25` under that ceiling, leaving an already-loud recording unchanged
  from `STD`; with no sample loaded the keys do nothing;
- `CLOSE`, and `Escape` or a click outside does the same.

The card's changes apply live — there is no draft and no save. A click on a file in the browser loops it as a preview; the
browser's `LOAD` imports the selected file raw (no gain applied) and reopens this card. On this path the **whole file** is
decoded — there is no ten-second cut on this path and no 21.8-second refusal: the recording is decoded in full, resampled
to mono at the engine's rate and stored as a mono i16 WAV under `<data>/sounds/<name>/<name>.wav`, one folder per sample.
A file already at that path is reused in place; an identical re-import reuses the same name and folder, never a `-2`, and
only a different recording under the same name lands beside as `<name>-2/<name>-2.wav`. An old flat
`<data>/sounds/<name>.wav` migrates into `<name>/<name>.wav` by rename the first time it is loaded or imported. The sample
browser has no normalise key on any door; the sampler and polysampler use the same `NORM STD` / `NORM MAX` keys on their
edit card for the selected zone's ten-second slice, and the vocoder's store and door are unchanged
([`26-the-sampler`](26-the-sampler.md), [`33-the-vocoder`](33-the-vocoder.md)). The song keeps only the stored name, so the original file is not needed after the import, and a saved sample is re-decoded when the song loads and when the audio rate
changes. The existing sampler's ten-second import shaping and the drum kit's length refusal are unchanged.

## Rolling notes past the bar

`RE-PLAYER` uses the shared roll: `ROLL` (or a click on the mini preview) opens the piano grid with the `LEN` selector and,
when a note is highlighted, the **`NOTE LEN`** field in the header. `LEN` still sets the modest length newly step-entered
chord notes receive, and is bar-bounded; `NOTE LEN` is the exact length of the highlighted note, accepts a decimal count of
grid cells from 1 to 65535 and commits on Enter or focus loss, refusing bad text or zero with `that is not a note length in
cells`. It is one undo step. The right-edge drag still resizes within the bar; lengths past the bar are set with `NOTE LEN`.
When a song key is set, the roll marks its in-key rows in the accent ink on the gutter label and with a small accent marker
at the gutter's left edge; the `CHOPPER`'s slice rows are never marked.

A note whose length passes the bar is drawn to the bar's right edge with a small triangle **continuation marker**. It keeps
playing past the loop point: a held note suppresses its own next start at its own column while it still runs, so a long note
holds through the loop instead of being struck again each bar. A note exactly one bar long starts on every bar; a different
note at the same column still starts; and a release tail after the gate has closed does not suppress anything. The rule holds
on all roll faces — `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY` — and on the MIDI-effect path
([`27-the-poly-sampler`](27-the-poly-sampler.md)); the CHOPPER's roll shows only its slice rows
([`36-the-chopper`](36-the-chopper.md)). On the monophonic `RE-PLAYER` a new note takes the one voice, as above.

## Learning

The six tone dials, the `ADSR` dials, the LFO controls (all six on each LFO, including the `ON`/`OFF` toggle appended after
`RETRIG` at saved-target index 5), and the device's `START`, `REPITCH`, `RESTART` and `STRETCH` are
learnable as device-scoped targets, like the sampler's `ZONE` and LFO controls. The `QUALITY` key is face-only and not
learnable. Every control in the `RANDOM` box is learnable as a device-scoped target: `REPEAT RANDOM`, the `MONO`/`POLY`
mode key (labelled `ROLL MODE` in the mapping browser) and the `KEY` toggle are toggles, `BARS` and `SCALE` (the sixteen scales) are selectors with pickup, `DENSITY`
is a dial with pickup, `FORCE NOW` is a trigger that snaps this device's pattern into the song key and `NOW` is a trigger that rolls this device's pattern at once from its own `DENSITY`, `SCALE` and
mode (or the song key while `KEY` is on). `START` is a dial and accepts a CC;
`REPITCH`, `RESTART` and `STRETCH` are toggles. `STRETCH` is one shared device-scoped target across the `SAMPLER`,
`POLYSAMPLER` and `RE-PLAYER`, labelled `STRETCH MODE` in the mapping browser. The shipped controller templates do not map
the new controls or the `RANDOM` box, so teach them with `LEARN`. The sample heading and the sample card are not learnable.
