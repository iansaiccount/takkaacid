# The polyphonic sampler

![The PolySampler's face with its mini preview](img/poly-face.png)

A fourth kind of device: **`POLYSAMPLER`** is the sampler's sound with a piano roll in place of the single-note step row. Add
one with `+` on the strip and pick `POLYSAMPLER` ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); it arrives on the same
patches and controls as [`26-the-sampler`](26-the-sampler.md), with the starter phrase already written into its roll rather
than into steps, so there is something to hear and edit at once. Every demo row loads its whole rack and timeline as an
unsaved `New song` from this face too, like any other face.

Its sample browser is the sampler's, with no normalise key on any door: `NEW PATCH FROM A SAMPLE` imports raw and opens the new patch's edit card, and `+ ADD A ZONE` returns to the edit card. A file already in that patch's folder is reused by its own name, and
identical audio already in that same folder is reused rather than copied beside, so adding the same recording to a patch a
second time writes nothing; a second `NEW PATCH FROM A SAMPLE` lands beside as `NAME (2)`; only different audio under the
same stem lands beside as `-2`. The edit card's `NORM STD` and `NORM MAX` keys rewrite the selected zone's stored WAV **in place**, with no copy or rename: `STD` peak-normalises the kept ten-second slice to `0.89`, while `MAX` peak-normalises to `0.89` then lifts a quiet body to an RMS of `0.25` under that ceiling, leaving an already-loud slice unchanged from `STD` ([`26-the-sampler`](26-the-sampler.md)).

Everything about the sound is the sampler's: the six tone dials, the one row of three effect boxes beneath them (`ADSR` first, then `LFO1` and `LFO2`; the `ADSR` box has `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`), the `ZONE` selector, each LFO box effect-style with its shape and destination keys on the left under the heading, `RATE`, `DEPTH` and `RETRIG` dials across the middle and an `ON`/`OFF` switch on the right, the boxes' destination routes (seven on LFO 2; `LFO 2` on LFO 1 only, moving LFO 2's rate from LFO 1), the patch box and edit
card (including the two-column sample browser behind `NEW PATCH FROM A SAMPLE` and the patch card's headphone audition button;
the `PATCH` card is the same shared bank card as the sampler's, with its `BANK:` selector, `search` filter row, `PREV`/`NEXT`
paging and `CLOSE`, the same bank list — `TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`, `Orchestral`, `Percussion`,
`Crazy`, `Forro` and `Your Patches` when you have patches — the pencil on every row and the `NEW PATCH FROM A SAMPLE` import key), the performance row, the
mixer strip, the effects and the device card all work identically. Its `RANDOM` box carries its
own per-device `DENSITY` and `SCALE` (launching on `50%` and `CHROM`), a `KEY` toggle at the bottom-left of the heading
column and a `MONO`/`POLY` mode key immediately right of `KEY`: `POLY` (unlit, the default) writes chord progressions and
`MONO` (lit) writes single-note lead lines; the mode key is saved with the device, learnable as the device-scoped
`ROLL MODE` toggle, and a session written before it existed opens on
`POLY`. The `KEY` toggle makes the roll, `NOW`, `REPEAT RANDOM` and played notes follow the song key ([`10-performance-row`](10-performance-row.md#harmonic-tracks-without-music-theory)); while it is on, `FORCE NOW` stands in the `SCALE` cell. The `STRETCH` key sits at the
left of the `DEVICE` box's bottom row, off at launch and reading `TAPE` while dark (`STRETCH` while lit), and works exactly as on the sampler: off, pitch and speed move together like a
tape; on, the keyboard, `TUNING`, `TRANS`, glide and the pitch LFO set pitch while the session tempo sets duration
relative to the default `130` BPM, so a 1/16th sample at `130` BPM stays a 1/16th at every tempo, and `STRETCH` is sampled
at note-on ([`26-the-sampler`](26-the-sampler.md)). Its `QUALITY` key sits immediately right of `STRETCH`, launching on
`LIVE` (lit) and toggling to `HI-Q` (dark), and chooses the stretch engine while `STRETCH` is on: `LIVE` is the default and
lighter engine in use; `HI-Q` is a spectral engine whose main benefit is for strings and pads, and it can have a
performance hit — more CPU per sounding voice (especially with many voices or chords), and about 0.6 MB of spectral
workspace reserved per sample-player voice (roughly 6 MB for a ten-voice sampler) even while `LIVE` plays, so `LIVE` does
not save memory. Short percussive one-shots may not benefit from `HI-Q`; with `STRETCH` off both play tape, and at identity
they sound essentially the same. `QUALITY` is sampled at note-on, is saved with the session, is face-only and not MIDI-learnable,
and a session written before the key existed opens on `LIVE`. Only `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` have it; the
CHOPPER has its own key and `DRUMS` is unaffected. What differs is the
pattern: a `POLYSAMPLER` plays **notes** with a start, a duration in whole grid cells, a pitch, a velocity and an accent, and
its middle band shows a mini preview of those notes instead of the step row. That mini preview is the taller band: it starts
ten design px below the knob band's effect boxes and ends ten design px above the three performance boxes, so the gaps
above and below it are equal; the monophonic step row keeps its shorter band, and filling that space on those faces
belongs to the next phase. The `ROLL` key switches the knob and step bands to the
full roll, leaving the three performance boxes visible below it; click the mini preview and it opens the roll too. `ROLL`
and `MIX` are alternative faces: opening one closes the other, and the `ROLL` key is lit while the roll is up. The `ROLL` key also appears on the `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY` faces, which share the roll ([`28-the-fm-machine`](28-the-fm-machine.md), [`31-the-junior`](31-the-junior.md), [`32-the-texzy`](32-the-texzy.md), [`35-the-re-player`](35-the-re-player.md), [`36-the-chopper`](36-the-chopper.md), [`37-the-ceazy`](37-the-ceazy.md), [`38-the-corgy`](38-the-corgy.md)).

A `POLYSAMPLER` is a pitched track too, so its two track slots can hold the audio effects or the three MIDI effects; its
roll notes, whole-cell lengths and live keys feed them just as the 303's steps do ([`25-the-effects`](25-the-effects.md)).

## The roll

![The roll open on a chord with overlapping notes, the song key C MAJ's rows marked in the gutter](img/poly-roll.png)

The roll takes the knob and step bands — from the top of the knob band to the bottom of the step band — and stops ten
design px above the three performance boxes. The top strip, the three boxes and the bottom action row stay on screen, and
the boxes stay visible and interactive while the roll is open. A compact **header row** sits
above the pitch grid with the **`LEN`** selector at its right: two up/down keys and a recessed well painted in the normal face font showing the number
of grid cells that newly step-entered chord notes receive. The allowed values are powers of two up to the bar plus the
bar's own length when that is not a power of two, so a `1/16` bar offers `1`, `2`, `4`, `8`, `16` and a `1/8T` bar offers
`1`, `2`, `4`, `8`, `12`; clicking the arrows wraps through them, and a grid change clamps the choice to a length the new
bar allows. Hovering the selector names the value (`Value: 4 cells`). Notes added by clicking an empty cell, `enter` or
the arrow keys stay length one; `LEN` shapes the next chord entered from a keyboard, and its length is still clipped to the
cells left in the bar. When a note is highlighted, a **`NOTE LEN`** field appears at the left of the header: it is that
note's exact length in cells, a decimal count from 1 to 65535, and it may run **past the bar**. Type a value and press Enter
or leave the field to set it; invalid text or zero is refused with `that is not a note length in cells`; the edit is one
undo step. The rest of the roll is a **two-octave
pitch view** of the whole bar: the gutter names each visible pitch row, the bar runs across the full width with one column
per grid cell, and the mouse wheel over the roll scrolls the pitch window up and down. When a song key is set, the rows
that belong to it are marked: their gutter label wears the accent ink and a small accent marker sits at the left edge of the
gutter; the black-and-white row shading is unchanged and a `CHOPPER`'s slice rows are never marked ([`10-performance-row`](10-performance-row.md#harmonic-tracks-without-music-theory)). The playhead wash follows the
sounding column while the transport runs, in the same direction `REVERSE` sets. Clicking (or holding) a pitch name in the
gutter previews that note through the selected machine; moving over the labels while held changes the pitch, and
releasing lets it go without touching the pattern. On a `CHOPPER` the roll is bounded instead: it shows only its slice
rows — the grid's `steps_per_bar()` rows from MIDI 36 upward — and does not scroll
([`36-the-chopper`](36-the-chopper.md)).

Each note is a block starting at its column and stretching across its length, on its pitch row; an accented note is filled
in the accent colour, and the selected note has an outline and a brighter handle at its right edge. A note lasts **whole grid
cells**: one cell is the shortest, and its length may run past the end of the bar. A note that passes the bar is drawn to the
bar's right edge with a small triangle **continuation marker** there, and `NOTE LEN` holds its exact length. Notes outside
the machine's playable range are kept in the pattern but hidden in the two-octave view, so the `OCT` selector can take a line
out of range and bring it back.

### Gestures on the roll

| Gesture | What it does |
|---|---|
| click an empty cell | add a length-1 note on that pitch row at that column, select it, and make the column the selection |
| click a note | select it and make its column the selection |
| drag a note | move it by whole cells and semitones; it keeps its length and stays inside the bar and the playable range |
| drag its right edge | resize it in whole grid cells inside the bar, from one cell to the end of the bar |
| type in `NOTE LEN` | set the highlighted note's length in cells from 1 to 65535, which may run past the bar; Enter or leaving the field commits, invalid text is a notice, and it is one undo step |
| double-click a note | remove it; the selection is cleared with it |
| Shift+click a note | toggle its accent |
| wheel over the roll | scroll the two-octave pitch window; a `CHOPPER`'s bounded slice rows do not scroll |
| click `LEN`'s up/down keys | step the length new step-entered chord notes receive through the bar's allowed lengths, wrapping at the ends |
| Ctrl+Z | undo the last edit made while the roll is open |

The arrow keys work on the roll while it is open: `left` / `right` walk the selected column, `up` / `down` transpose the
selected note (or the last pitch when no note is selected), `enter` toggles a length-1 note at the selected column, and
`delete` / `backspace` removes the selected note. The computer keyboard still plays the machine as an instrument; it only
writes into the roll when `STEP` is on or `shift` is held, the same rule as the mono step editor. **Step entry requires
`ROLL` to be open**: a note arriving from a MIDI keyboard or the computer keyboard is collected in a pending chord at the
selected column and played pitch, and **the last note is released** before the whole chord is written there. Releasing one
note of a held chord does not write a partial chord; the chord lands once, with one undo entry, and `STEP` walks the
selection on to the next column once while `shift` leaves it where it is. Each new note takes the `LEN` length clipped to
the cells left in the bar, a MIDI note's velocity and accent, or the computer keyboard's default velocity and no accent. An
existing note at the captured column and pitch keeps its length; a computer key also keeps its velocity and accent while
MIDI replaces them. A missing release — a card opened, the roll closed, a device or pattern changed, or window focus lost —
drops the pending chord without writing anything. Outside the roll the mini preview is read-only and incoming notes are not
written into a hidden pattern.

`Ctrl+Z` undoes the last edit made while the roll has been open: every click, key, step entry and whole drag is one undo
step, with no limit while the roll stays open. Saving with the roll still open keeps the history.
Closing the roll accepts the edits and clears the undo history.

## Playing a chord

A `POLYSAMPLER` plays **every note that starts on a step** through the sampler's ten-voice pool, up to ten together. A longer
note holds through the rests and other notes that follow it, and ends after its own length in playback steps; a length past
the bar keeps counting across the loop. **While a sequence note is still held, its own next start at its start column is
suppressed**, so a note longer than the bar holds through the loop instead of being struck again when the bar wraps. A note
exactly one bar long releases just before its next start, so it still starts on every bar; a different note at the same
column still starts; and a release tail after the gate has closed does not suppress anything. The same rule runs on every
roll face — `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY` — and on the MIDI-effect path. Two overlapping notes on the
same pitch take two voices, so each ends on its own schedule; a new note does not cut a held note of another pitch. The
eleventh simultaneous voice steals the quietest, and the oldest if they tie. Under `REVERSE` a note starts when its own
start column reaches the sounding step and lasts its length in playback steps from there. Roll notes do not carry `SLIDE`;
the roll's notes are whole cells and chords, not the 303's monophonic glide.

Each voice's level follows the amp envelope: its attack and decay shape the front, sustain holds it while the note is held,
and release rings on after the note's length ends — a long release lets one chord overlap the next.

## The roll and the rest of the panel

- **`GRID`** (the `PATTERN` box's selector) steps through the same three grids. A narrower grid **holds** the notes whose start column falls outside the new bar:
  they stay in the pattern and silent, and widening the grid plays them again. The status line counts those notes held for
  a note face, exactly as it counts held steps for a step face, and `LEN` clamps to a length the new bar allows
  ([`23-pattern-grids`](23-pattern-grids.md)).
- **`NOW`** writes from the `RANDOM` box's per-device `DENSITY` dial, `SCALE` picker and `MONO`/`POLY` mode key — or
  the song key while the device's `KEY` is on. In
  **`POLY`** (the default, unlit) it writes a **chord progression**: triads with smooth voice-leading, **2 chords below
  1/3, 4 below 2/3, then 8 up to the grid size at 100%** (one chord per cell), at least one always landing. In **`MONO`**
  (lit) it writes a **single-note lead line**: one-cell notes at most one per cell, pitched from the scale in C2–B3
  (MIDI 36–59), as full as `DENSITY` says, at least one note guaranteed and 100% putting a note on every cell. Both leave
  the step half of the pattern untouched and keep notes held past a narrower bar; `REPEAT RANDOM` follows the same mode
  and dials. `CLEAR` empties the notes as well as the steps and
  still asks twice; the `OCT` selector transposes the notes with the rest of the pattern
  ([`10-performance-row`](10-performance-row.md)).
- **Copy and paste** carry the whole pattern — notes, note lengths, steps and grid. Pasting a pattern with no notes onto a
  `POLYSAMPLER` converts its sounding steps into notes at their columns, carrying pitch, velocity, accent and length
  clipped to the bar, and drops slides; a pattern that already has notes is pasted verbatim
  ([`21-copy-and-paste`](21-copy-and-paste.md)).
- The **bank, song and rack** files keep notes and step lengths with the pattern; a pattern written before notes existed
  opens with none and every step length at one.
- **Learning.** The face's six dials, the four amp-envelope dials, `ZONE`, the `STRETCH` toggle and both LFOs teach explicit device targets as on the sampler; each LFO has six learnable controls, including the `ON`/`OFF` toggle appended after `RETRIG` at saved-target index 5, and the `QUALITY` key is face-only and not learnable. The shared keys that carry a target teach theirs too — the `OCT` selector's arrows, `SHUFFLE`, `REVERSE`, `STEP`, `ROLL` and `MIX` — and every control in the `RANDOM` box is learnable as a device-scoped target: `REPEAT RANDOM`, the `MONO`/`POLY` mode key (labelled `ROLL MODE` in the mapping browser) and the `KEY` toggle are toggles, `BARS` and `SCALE` (the sixteen scales) are selectors with pickup, `DENSITY` is a dial with pickup, `FORCE NOW` is a trigger that snaps this device's pattern into the song key and `NOW` is a trigger that rolls this device's pattern at once from its own `DENSITY`, `SCALE` and mode (or the song key while `KEY` is on); `CLEAR` and the `GRID` selector have no target
  ([`14-midi`](14-midi.md)). No shipped template maps the `RANDOM` box controls, and a click in a learn session picks the target instead of changing the control. `STRETCH` is the shared device-scoped `STRETCH MODE` target
  (`SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`).
