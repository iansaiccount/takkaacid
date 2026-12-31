# The computer keyboard

The keyboard on your desk is both an **instrument** and an **editor**, and which one it is depends on what is held down. It
is worth ten minutes of practice, because a line typed at the keyboard is quicker to make than a line clicked into a step
row.

## As an instrument

```
A W S E D F T G Y H U J K
```

C, C#, D, D#, E, F, F#, G, G#, A, A#, B, C — a chromatic scale on the home row, the same layout most sequencers and DAWs
use. `Z` and `X` move the octave down and up, between two octaves down and two up.

A held key keeps the note sounding; the gate closes when every mapped key is up. On a monophonic machine (`ACID` and
`RE-PLAYER`) there is one voice, so a computer key and a MIDI keyboard play the same voice on the device the panel is showing
and the last one pressed wins. The sampler family plays up to ten voices, and the poly faces sound chords: a held chord reaches
the device on the panel and every pitched device in a `KEY LOCK` chain. A `KEY LOCK` chain moves the computer keyboard's target
to its devices: the letters play every locked pitched device and `Z`/`X` changes the octave on every one of them (a drum target
ignores letter keys); a machine not in the chain hears nothing, and only a chain of just the selected device keeps the step and
roll editing below. On the monophonic machines a key released while a MIDI note is sounding ends that note too — one voice, one
gate.
On a drum device the letters play nothing — its voices belong to the grid — except `h`, which strikes the selected voice;
`l` / `b` / `p` choose a side of that voice's filter, and `up` / `down` walk the grid's selection instead
([`22-the-drum-machine`](22-the-drum-machine.md)).

What you hear when you play a key is the same pitch that key would write into a step, so auditioning and editing can never
disagree about which note is which.

With a `KEY LOCK` chain on anything other than just the machine on the panel, the chain is not the one you are editing, so
the computer keyboard only auditions on every locked pitched device: `shift` and `STEP` write nothing into the selected
machine's step or roll, and the locked faces are not edited either. A chain of just the selected device keeps the step
and roll editing below. A key held when the chain, route or selection moves is released on every device it was pressed on
before it can sound on another ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)).

## Shift shortcuts

Holding **`shift`** reveals the shortcut letter on each face button that has one — underlined where the caption
contains it, or appended beside the caption where it does not (`NOW` shows `NOW R`). The face and navigation shortcuts
are:

| Shortcut | Control |
|---|---|
| `Shift+C` | `CLEAR` — first press arms, second clears |
| `Shift+R` | `NOW` — generate a random pattern now with the focused device's density, scale and mode |
| `Shift+I` | `GRID` |
| `Shift+V` | `REVERSE` the displayed device |
| `Shift+L` | toggle the sticky `LEARN` session |
| `Shift+B` | `BANKS` |
| `Shift+P` | `STEP` |
| `Shift+O` | `ROLL`, on a roll face only |
| `Shift+M` | `MIX`, the same as `Shift+Tab` |
| `Shift+N` | `REPEAT RANDOM`, on the focused device |
| `Shift+Q` | toggle the timeline view and the device view |
| `Ctrl+S` | save the session |
| `F9` | `RECORD` — arm, cancel or end a record pass |
| `Shift+F9` | arm or disarm the selected device's note record arm |
| `Ctrl+Shift+F9` | arm or disarm the selected device's automation record arm |
| `,` / `.` | step the song playhead back / forward one bar |

No shortcut uses a musical note key or an octave key: the note letters and `Z`/`X` still play, write or move the
keyboard's octave as above. Face and navigation shortcuts are refused while a card is up or a learn session is active,
matching the face buttons; `Shift+L` and `Escape` stay available, and the transport, tempo, pattern, help, settings and
device shortcuts keep their card rules. `Shift+C` still arms and clears, `Shift+R` generates a random pattern now (`NOW`), `Shift+N` toggles `REPEAT RANDOM`, `Shift+I` cycles the grid and
disarms `CLEAR`, `ROLL`/`MIX`/`TIMELINE` close the other face and end the roll session as the buttons do, and `Shift+Q` toggles the timeline view and the device view. `Shift+?` opens help.

Holding **`ctrl`** reveals the `Ctrl` shortcut letter: the `C` on `COPY`, the `S` on `SAVE`, and the `V` on `PASTE` —
which shows its `V` while Ctrl is held, as long as the clipboard holds a pattern to paste. A `PASTE` with nothing
pastable is greyed out and unclickable, and reveals no `V`. Inside the timeline view, every header and clip-band key
carries its `Ctrl` chord too; holding `Ctrl` underlines that letter, appending it beside the caption where the caption
does not print it (`ENV J`, `UNDO Z`, `CAPTURE K`, `PLACE G`, `DELETE B`). Holding both modifiers reveals neither.

| Shortcut | Control |
|---|---|
| `Ctrl+P` | toggle the timeline source between `PATTERN` and `SONG` |
| `Ctrl+L` | toggle `LOOP` |
| `Ctrl+I` | toggle the `CLIP` record target |
| `Ctrl+O` | toggle the `SONG` record target |
| `Ctrl+R` | cycle `OVERDUB` and `REPLACE` |
| `Ctrl+U` | `UNDO REC`, the same as `Ctrl+Backspace` |
| `Ctrl+E` | `EDIT` the selected bar, the same as double-click |
| `Ctrl+F` | toggle `FOLLOW` |
| `Ctrl+N` | toggle `SNAP` |
| `Ctrl+H` | switch `TOUCH` and `LATCH` |
| `Ctrl+A` | open the `LANE` picker |
| `Ctrl+J` | toggle the `ENV` clip-envelope view |
| `Ctrl+Z` | `UNDO` the last timeline or bar edit |
| `Ctrl+T` | `SPLIT` the selected clip |
| `Ctrl+D` | `DUP` the selected clip |
| `Ctrl+M` | `MAKE UNIQUE` the selected clip |
| `Ctrl+K` | `CAPTURE` the selected bar's pattern |
| `Ctrl+G` | `PLACE` the selected pattern |
| `Ctrl+B` | `DELETE` the selected clip or automation point |

The timeline's `Ctrl` chords are claimed only while the timeline view is open, so they never take a key from the face
behind it.

## As an editor

Hold **`shift`**, or turn **`STEP`** on, and the same letters stop playing and start writing. The note goes into the
selected step instead of the voice. With a `KEY LOCK` chain on anything other than just the device on the panel, `shift`
and `STEP` write nothing: the keys only audition on every locked pitched device.

- With `shift` down the selection stays put: good for correcting one step.
- With `STEP` on, a key **down** writes and the key **up** walks the selection on by one: good for typing a phrase left to
  right.

On a roll face (`POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY` or `CORGY`), the same editing keys collect a held chord: press every note of the chord, and the whole
chord is written at the captured column when the last note is released, with `LEN`'s length and one walk of `STEP` if
`STEP` is on. Releasing a chord key early does not write a partial chord; a card opened, the roll closed, a device or
pattern changed, or window focus lost cancels the pending chord without writing it. Mouse-added roll notes stay length
one.

The four keys that do the editing, in the order you will meet them:

- `left` / `right` move the selection one step.
- `up` / `down` move the selected note up or down a step.
- `enter` turns the selected step on and off.
- `backspace` empties it to a rest, while you are editing.

On a drum device the same keys edit the grid, because a step there holds sixteen voices and no note: `left` / `right` move the
selected step, `up` / `down` move the selected voice, `enter` writes that voice into that step and `shift+enter`
accents it. `l` / `b` / `p` choose the low, band or high side of the selected voice's filter: the filter is an arrow picker
whose tooltip names the `l`, `b` and `p` keys, while the letter that presses a control is underlined on it — `H` on `HIT`.
Nothing is written as a note, and the selection does not walk on after a write. With `STEP` lit (or `shift` held) a GM drum
MIDI note writes its voice's hit into the selected step and its release walks while `STEP` is lit, so a pad types a drum
line; the computer letters still write nothing on drums ([`22-the-drum-machine`](22-the-drum-machine.md)).

`R` or `F9` is the deck's `RECORD` key: it arms, cancels or ends a record pass in the timeline view, `Shift+F9` and
`Ctrl+Shift+F9` toggle the selected device's note and automation record arms, and `Ctrl+U` or `Ctrl+Backspace` is the keyboard shortcut
for `UNDO REC`, which walks back through recorded passes. `,` and `.` step the song playhead back and forward one bar. While a timeline bar is open in the machine's own
editor, `left` / `right` step to the neighbouring covered bar, `Ctrl+Z` undoes the timeline edit, and `Escape` goes back to
the timeline. With the timeline open, the `Delete` key removes the selected clip (or the selected automation point), the
same as the timeline view's `DELETE` key. Everything else — the transport, the tempo, `shift+left` / `shift+right` for the next pattern, `Ctrl+1`…`Ctrl+8` for the
device on the panel, `F3` for its card, `Ctrl+C` / `Ctrl+V` for the pattern, and the cards themselves — is on one table in
[`20-reference`](20-reference.md), so there is only one list to keep right.

## Why one voice is not a limitation

The acid device is a bass machine: one line, one oscillator, one filter. Its keyboard being monophonic is the instrument being
honest about what it is — and it is why pressing a key while a note is playing does the expected thing, rather than stacking
notes the acid would have to drop.

That is the acid's rule, not every machine's. The sampler family sounds up to ten voices, the poly faces (`POLYSAMPLER`, `FM`,
`JUNIOR`, `TEXZY`, `CEAZY`, `CORGY`) sound chords from the piano roll, the `CORGY` gives sixteen voices in `SINGLE` and eight in
`DOUBLE`, the `CEAZY` eight or four, the `RE-PLAYER` one, and a drum machine's sixteen voices belong to the grid — a letter key
pressed on `DRUMS` sounds nothing except `h`, which strikes the selected voice, while `l` / `b` / `p` pick its filter side and
the arrows walk its voices ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)). What the rack gives you is up to eight machines
side by side, each with its own line, voices and inputs, and any number of them can be put in the keyboard chain with `KEY LOCK`
to play from the computer keyboard and the controller's notes at once.

If you want a line that talks, the acid is the one, and the keyboard is the fastest way to write it. If you want chords, add a
poly machine to the rack.
