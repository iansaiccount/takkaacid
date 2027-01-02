# Reference

Three tables and the files: every gesture, the factory controller map, and the words the panel prints.

## Keys and gestures

**On a step key**

| Gesture | What it does |
|---|---|
| click | select the step |
| ctrl+click | note on or off |
| shift+click | accent |
| alt+click | slide |
| drag up or down | change the pitch |
| drag a lit step sideways | on a sampler, set its note length in whole grid cells, up to the bar's end |
| double-click | clear the step to a rest |

**On a knob**

| Gesture | What it does |
|---|---|
| drag up or down | the whole sweep in one short pull |
| shift+drag | a tenth of the movement |
| wheel | nudge |
| double-click | back to the centre of the sweep |

**On the mixer**

| Gesture | What it does |
|---|---|
| click a strip | select that device for the panel |
| drag a strip's fader | that machine's `VOLUME`; up is louder |
| drag `PAN` | move the strip in the image; centre is unity in both channels |
| drag `TRK1` | how much of the strip goes into its own first slot — or, when that slot is inserted, its wet/dry mix |
| drag `GLB1` | how much of it goes into the rack's shared first slot |
| drag `TRK2` | how much of it goes into its own second slot — or, when that slot is inserted, its wet/dry mix |
| drag `GLB2` | how much of it goes into the rack's shared second slot |
| click `PRE` / `POST` | where **every** send from this strip is taken: before the fader and after the mute, or after both |
| click a slot's heading | open the picker for that row — `TRACK` for the selected strip, `GLOBAL` for the rack |
| click a picker row | make that slot that kind, and close the card; the knob positions stay where they were, except `PUMP`, `AMP`, `ROBOT` and `MUTATOR` start at their launch positions |
| click a mutator's `ENV` / `GATE` key or its destination key | flip the follower between following the level and gating, or cycle the LFO destination `VCF` → `BOTH` → `VCA` |
| click the routing toggle under a track slot's `ON` key | move that slot between the channel and beside it; it reads `SEND` (the default) or lit `INSERT`, and nothing is cut |
| click `MUTE` | silence the strip without stopping it; a normal click toggles only that strip's mute without changing any other muted strip, and `Shift`-click isolates it — muting that strip and unmuting every other muted strip, or clearing it when it is the only muted one |
| click `SOLO` | hear this strip and silence the others; a soloed strip plays even when muted by hand, and a normal click isolates that strip (or clears it when it is the only one soloed) while `Shift`-click adds it to the solo chain or removes only that strip when it is already in it; clearing solo restores every manual mute |
| click the keyboard lock key | put this strip in the keyboard chain: every locked device hears notes from every open port and the computer keyboard, overriding `NOTE FOCUS` and its `PORTS`/`CHANNEL` filters (not `CTRL ONLY`); a normal click isolates that strip (or clears it when it is the only one locked), and `Shift`-click adds it to the chain or removes only that strip when it is already in it |
| click the automation lock key | put this strip in the automation chain: `FOCUSED` device-scoped mappings drive every locked device while explicit `DEV n` mappings and rack/global targets stay; a normal click isolates that strip (or clears it when it is the only one locked), and `Shift`-click adds it to the chain or removes only that strip when it is already in it |
| drag the master fader | the whole rack's output level; while a `MASTER` lane drives the playing song the fader shows the driven value and follows the automated-control takeover rule |
| click an `ON` key | switch that effect on or off; a reverb clears its tail, a delay fades it out |
| click the compressor's `FAST` / `SLOW` key | the attack: a transient caught in 5 ms, or let through for 35 |
| click the compressor's `SC` key | open the `SIDECHAIN` card: `SELF` or another track, one click, and the card closes |
| click a MIDI effect's `UP` / `DOWN` key | chord strum direction, or arpeggiator order |
| click a MIDI effect's `HOLD` key | latch the arpeggiator's held notes until the next new note, bypass, kind change, stop or pause |
| drag a MIDI detent knob | `TIME` and `RATE` land on divisions, `TYPE` and `SPREAD` on chord choices, `OCTAVES` on 1–4 |
| click the sidechain card's `PRE` / `POST` key | where the key is taken from the track that was picked: before its fader, or after it — the card stays open |
| drag `TIME` | the delay's repeat: a division of the tempo, or free milliseconds with `FREE` on |
| click `FREE` | swap `TIME` between the tempo's divisions and a free time |
| click `PING` | throw the repeats across the image |
| drag `LOW`, `MID`, `HIGH` | the EQ's three bands, flat at the centre and 15 dB either side |
| drag or click a `GLOBAL` rack effect or rack EQ control while a song lane drives it | the driven value is what shows — a dial with the circular accent ring, a key with a rectangular accent outline, and `(automated)` in a continuous control's hover readout; the hand is refused outside a capturing recording pass, and during a `RACK` `AUTO` + `SONG` recording pass the hand takes over and records points into the rack lane |

Every mixer strip control, including `SOLO`, `KEY LOCK` and `AUTO LOCK`, and every effect band control can be taught to the
performance map ([`14-midi`](14-midi.md), [`29-performance-templates`](29-performance-templates.md)): the strip fader, `PAN`,
the four sends, `PRE`/`POST`, `SOLO`, `MUTE`, `KEY LOCK` and `AUTO LOCK`,
and the focused band's nine knobs, two switches and `ON`, each either for the focused row or an explicit device/band
(`DEV n <name>`, `TRACK FX 1`, `GLOBAL EQ` and so on). The face's tone dials, `SWING`, `PATTERN`, octave, transpose and
`REVERSE`, the sampler's and polysampler's `ZONE`, the `STRETCH` toggle shared by the sampler, PolySampler and RE-PLAYER
(the `STRETCH MODE` target; the `QUALITY` keys beside it on those faces are face-only and not learnable), the FM machine's `ALGO`, the RE-PLAYER's `START`, `REPITCH` and
`RESTART`, the CHOPPER's `STRETCH`, `SPEED`, `REPEAT RANDOM` and `AMOUNT` (its `QUALITY` key is face-only and not learnable), all the sampler-family machines' LFOs — each LFO's six controls, including the `ON`/`OFF` switch as a toggle appended after `RETRIG` at saved-target index 5, with no shipped template mapping it — and their amp-envelope dials, and the selected drum voice's dials, filter,
hit and mute, and the drum machine's `SWAP` and `SWAP RESET` can all be taught too (the kit picker is a door and not
learnable, like the other heading buttons). The timeline's drawn lane arm icons,
the deck's `RECORD`, `BACK` and `FWD` keys, and the `PERFORMANCE` rows for `RECORD`, `ARM NOTE`, `ARM AUTO`, `BAR BACK` and
`BAR FORWARD` can be taught too. Every control in the `RANDOM` box is learnable as a device-scoped `PATTERN MAPPINGS`
target: `REPEAT RANDOM`, the `POLY`/`MONO` mode key (labelled `ROLL MODE` in the mapping browser), the drums' `SWAP` and
the `KEY` toggle are toggles,
the drums' `SWAP RESET` and the `FORCE NOW` key are triggers, `BARS` (1–16) and `SCALE` (the sixteen scales) are selectors with pickup, `DENSITY` is a dial with pickup, and `NOW` is a
trigger that rolls the bound device's pattern at once from that device's own `DENSITY`, `SCALE` and mode (or the song key
while `KEY` is on; on the selected device the face follows, disarms a pending `CLEAR` and cancels step entry; an explicit
`DEV n` binding rolls without switching focus; either marks the session unsaved). No shipped template maps any of them,
and a click in a learn session picks the target instead of changing the control; the top band's song-key picker is
face-only and not learnable. The CHOPPER's bottom-right cell is `AMOUNT`, already learnable as its
own target, and an older saved chopper repeat binding still applies, labelled `CHOPPER REPEAT` in the mapping browser.
On a CEAZY the machine's own four dials, nine pickers, four box keys and patch card are not learnable, and on a CORGY
its own seven dials, six pickers, four box keys and patch card are not learnable either: MIDI learn for the Ceazy- and
Corgy-specific controls is deferred and not yet offered, and no shipped template maps them; the shared `ADSR` box keeps
its ordinary amp-envelope targets and the shared `RANDOM` box its usual device-scoped targets.
A face pick names its current machine; a `FOCUSED` device-scoped target follows the automation chain — every locked
device — when one is set, else the selected strip, while an explicit `DEV n` target stays on that machine. Both locks can
be taught with `LEARN`, and neither is saved with the session or a rack file.
**On a strip cell**

| Gesture | What it does |
|---|---|
| click | put that device on the panel |
| click `S` | solo that device: hear it and silence the others, without changing their manual mutes; a normal click isolates that device (or clears it when it is the only one soloed), and `Shift`-click adds it to the solo chain or removes only that device when it is already in it |
| click `M` | mute that device; a normal click toggles only that device's mute without changing any other muted device, and `Shift`-click isolates it — muting that device and unmuting every other muted device, or clearing it when it is the only muted one |
| click `KEY LOCK` | put that device in the keyboard chain: every locked device hears notes from every open port and the computer keyboard, overriding `NOTE FOCUS` and its `PORTS`/`CHANNEL` filters (not `CTRL ONLY`); a normal click isolates that device (or clears it when it is the only one locked), and `Shift`-click adds it to the chain or removes only that device when it is already in it |
| click `AUTO LOCK` | put that device in the automation chain: `FOCUSED` device-scoped mappings drive every locked device while explicit `DEV n` mappings and rack/global targets stay on their own; a normal click isolates that device (or clears it when it is the only one locked), and `Shift`-click adds it to the chain or removes only that device when it is already in it |
| drag | move the machine to another slot; the panel follows it |

**On the `RANDOM` box**

| Gesture | What it does |
|---|---|
| drag `DENSITY` | how full `NOW` makes the pattern, saved with the device and launching at `50%`: on the 303 and sampler the chance each step sounds; on a CHOPPER how full the fresh slice pattern is; on `DRUMS` how many of the sixteen voices strike on each step, dimmed and face-inert while `SWAP` is lit (its stored value is kept, and learned or controller writes still update it); on the seven chord faces in `POLY`, 2 chords below 1/3, 4 below 2/3, then 8 up to the grid size at 100% (one chord per cell), and in `MONO` the chance each grid cell holds a note, 0 leaving one guaranteed note and 100% putting a note on every cell |
| click `KEY` | on the nine scale-bearing faces, toggle whether this device follows the song key: the key sits at the bottom-left of the heading column, lit while `KEY` is on, and dimmed and face-inert while the song key is `OFF` (a stored on state resumes when a key is chosen). With `KEY` on and a song key set, `NOW` and `REPEAT RANDOM` draw from the song key, played notes snap to it, the roll marks in-key rows and the `SCALE` picker is replaced by `FORCE NOW`; off, all behaviour is as before. Learnable as the device-scoped `KEY` toggle, saved with the device, no shipped template maps it |
| click `FORCE NOW` | on a scale-bearing face while `KEY` is on and a song key is set, snap every pitch in the current pattern to the nearest note in the song key, keeping timing, lengths, accents, slides, velocities and rests; an in-bar rest's stored pitch snaps too, so in a key other than C even an all-rest bar can move; the pattern is untouched until clicked and the session is marked unsaved only if a pitch in the pattern moved; learnable as the device-scoped `FORCE NOW` trigger, no shipped template maps it |
| click `SCALE`'s up/down keys | step the scale arrow picker through the sixteen scales, wrapping at the ends — `CHROM`, `MAJOR`, `MINOR`, `DORIAN`, `MIN PEN`, `MAJ PEN`, `PHRYG`, `LYDIAN`, `MIXO`, `LOCRIAN`, `HARMIN`, `MELMIN`, `PHR DOM`, `BLUES`, `WHOLE` and `DIMIN` — rooted on C, saved with the device and launching on `CHROM`; on chord faces it chooses the progression's harmony in `POLY` and the lead line's pitch set in `MONO`; absent while `KEY` is on, when `FORCE NOW` stands in its cell |
| click `NOW` | roll a fresh pattern from this device's `DENSITY`, `SCALE` and mode (or from the song key while `KEY` is on): a step line on the 303 and sampler, one-cell slice notes from the slice rows on a CHOPPER, a hit-mask roll at `DENSITY` on `DRUMS` (or a voice-mapping reshuffle with `SWAP` lit, leaving the pattern untouched), and on the seven chord faces a chord progression in `POLY` or a single-note lead line in `MONO`; each step's accent, slide and velocity stay (a drum hit keeps its accent only while it survives) |
| click `REPEAT RANDOM` | roll the live pattern from this device's `DENSITY`, `SCALE` and mode (or from the song key while `KEY` is on) every `BARS` bars, off at launch; on the sampler it rolls the step line matching `NOW`, on the CHOPPER it re-chops by `AMOUNT`, and on `DRUMS` it rolls hit masks at `DENSITY` with `SWAP` off or reshuffles the voice mapping with `SWAP` on; turning it off commits the evolved pattern into the bank like a hand edit (a `SWAP`-on drum reshuffle commits nothing) |
| click the mode key (`POLY` / `MONO`) | on the seven chord faces only, toggle between `POLY` chords (up to one chord per grid cell at full `DENSITY`) and `MONO` single-note lead lines (one-cell notes in C2–B3, MIDI 36–59, at most one per cell); it sits in the heading column immediately right of `KEY`, reads `POLY` unlit at launch and `MONO` lit, is learnable as the device-scoped `ROLL MODE` toggle (no shipped template maps it), is saved with the device, and a click marks the session unsaved; `ACID`, `SAMPLER`, `DRUMS` and `CHOPPER` have no mode key |
| click `SWAP` | on `DRUMS` only, toggle the device's runtime voice-mapping mode: lit, `NOW` and each `REPEAT RANDOM` cadence reshuffle the mapping instead of rolling hits, `DENSITY` is ignored and dimmed, and the session is not marked unsaved; learnable as the `SWAP` toggle, no shipped template maps it |
| click `RESET` | on `DRUMS` only, restore the identity voice mapping (each trigger row on its own voice), leaving `SWAP` as set and the pattern untouched; learnable as the `SWAP RESET` trigger, no shipped template maps it |

**On a sampler**

| Gesture | What it does |
|---|---|
| drag a dial | that tone knob — `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` |
| click `TAPE` / `STRETCH` | toggle pitch-preserving stretch, labelled `TAPE` while off at launch (dark) and `STRETCH` while on (lit); off, the keyboard's pitch and the sample's playback speed move together like a tape and the tempo does not alter the read rate; on, the keyboard sets pitch while the session tempo sets duration relative to the default `130` BPM, so a 1/16th sample stays a 1/16th at every tempo, sampled at note-on so live tempo changes adjust a sounding note at the same pitch |
| click `QUALITY` | choose how `STRETCH` stretches while it is on: `LIVE` (lit at launch, the default) is the lighter engine in use; `HI-Q` (dark) is a spectral engine whose main benefit is for strings and pads, with a performance hit (more CPU per sounding voice, especially with many voices or chords; about 0.6 MB of spectral workspace reserved per sample-player voice, roughly 6 MB for a ten-voice sampler, even while `LIVE` plays, so `LIVE` does not save memory); short percussive one-shots may not benefit; with `STRETCH` off both play tape; sampled at note-on, face-only and not learnable, saved with the session, and a session written before the key existed opens on `LIVE` |
| drag a dial in the amp row | that amp-envelope control — `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` |
| click `ZONE`'s up/down keys | pick which of the patch's zones sounds for a key that reaches none of them; each click steps one zone and wraps at the ends, and a one-zone patch stays at `01` |
| click `ZONE` or its arrows, then press `up` / `down` | select the `ZONE` selector; the arrow keys step it and wrap at both ends |
| click the patch name | open the shared patch card: the `BANK:` selector (`TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`, `Orchestral`, `Percussion`, `Crazy`, `Forro` and `Your Patches` when you have patches), a `search` filter row, a row per patch with the playing one lit and a pencil on every row, the audition headphone beside `PATCH`, `NEW PATCH FROM A SAMPLE`, `PREV`/`NEXT` paging, a `PAGE n / m` readout and a window that scrolls with the wheel |
| click a patch row | make that patch the machine's; the card closes, the six dials take its launch positions, and `VOLUME` and both LFOs stay; a custom patch the other kind made is copied into this kind's folder first |
| click the headphone button | toggle the audition, whose tip reads `AUDITION`: while it is lit the card loops the first sounding zone of the patch row the pointer is on through the output, moving the pointer off the rows or a second click silences it |
| click `NEW PATCH FROM A SAMPLE` | open the sample browser (`CHOOSE A SAMPLE`): a click previews a file by looping it, `LOAD` imports it raw as a patch of your own named after it and rooted at the note it is sounding, and the new patch's edit card opens on the draft; `CANCEL` loads nothing |
| click the pencil on any patch row | a patch of your own becomes the playing patch and opens its edit card, `EDIT <NAME>`, with a patch the other kind made copied into this kind's folder first; a factory patch exports a temporary copy into `Your Patches` (suggested `NAME (2)`) and opens it with the rename field focused, so you name it before `SAVE`; `CANCEL` or `DELETE PATCH` discards a pending copy and restores the factory patch, which is never written |
| click `RENAME` | swap the title for the name field; Enter or clicking elsewhere in the card folds the name into the draft, Escape cancels the field, a taken name lands beside as `(2)`, and the rename moves only this kind's copy while devices of that kind follow it |
| click a row in `ZONES` | select that zone for the editor and write the same `ZONE` value the face reads; the wheel scrolls the list; a zone whose root key cannot play it starts its row with `! ` and the `ZONES` caption shows `! ` plus that zone's warning when selected (`ZONE n ROOT <note> SHARED WITH ZONE m` or `ZONE n ROOT OUTSIDE KEYBOARD`), or `! N ROOT WARNING` / `! N ROOT WARNINGS` when another zone is warned |
| click `+ ADD A ZONE` | open the sample browser (`CHOOSE A SAMPLE`) to pick a recording to add to the patch playing as a zone of the draft — a WAV, an MP3, a FLAC, an OGG or an M4A; a newly created WAV is staged in the folder until `SAVE`, a reused file is left alone, and the edit card reopens on the draft |
| click `DELETE ZONE` twice | remove the selected zone from the patch document; its WAV stays in the folder |
| click `DELETE PATCH` twice | delete this kind's copy and its folder at once and take it off the devices of that kind that were playing it; it does not wait for `SAVE` |
| click `RANGE` low/high `-` / `+` | move that edge one key; `low` moves the previous zone's shared boundary, `high` this zone's; the clamp keeps each distinct-root zone's root key (the nearest MIDI key to its root) inside its own range and every zone at least one key, so a boundary cannot cross its own zone's or the next zone's root key; a warned mapping appends `warning: ...` to the status line |
| click `AUTO` beside low or high | return that one edge to the geometric midpoint; the other edge's override stays; the auto boundary is clamped to keep each zone's root key inside its range |
| click `ROOT` `-` / `+` | move the selected zone's root a semitone, keeping its measured cents and re-laying the auto map; duplicate roots share one slot and range so the later duplicate warns `ZONE n ROOT <note> SHARED WITH ZONE m`, and an out-of-keyboard root warns `ZONE n ROOT OUTSIDE KEYBOARD`, appended to the status line as `warning: ...` |
| click `DETECT` | re-measure the selected zone's root from its current playback region — the trimmed start-to-end region, not the whole file — setting the draft's root and re-laying the key ranges with the root-key clamp; nothing is written until `SAVE` and `CANCEL` discards it; a region with no pitch leaves the root unchanged and notices `no pitch found in ZONE N; root unchanged`, while a hit notices `detected ZONE N root <note> <hz> Hz`, and any root-key warning adds `warning: ...` to the notice |
| click `LEVEL` `-` / `+` | move the selected zone's level five percent between 0 and 100% |
| drag a handle | move the selected start, end, sustain start or sustain end; release commits one trim |
| click `START` / `END` / `SUS START` / `SUS END` | select that trim handle (the selected one is lit; the sustain keys need `LOOP` on) |
| type in `TIME`, press Enter or click away | move the selected handle to that time in seconds; invalid text is a notice |
| click `-` / `+` | move the selected handle one period of the file's measured root |
| click `SNAP` | move the selected handle to the nearest rising zero crossing within a period |
| click `LOOP` | turn the sustain loop on or off; turning it back on while the card is open restores the pair; the sustain handle keys work only while it is on, and the loop is independent of the playback start and end |
| click `RESET` | restore the region the import recorded from the whole file |
| click `MASH` | roll a random start and end and may turn the sustain loop on or off, keeping a substantial span that begins in the body so the sample still sounds |
| click `NORM STD` | rewrite the selected zone's stored WAV in place — the same file, no copy or rename — peak-normalising the kept ten-second slice to `0.89` |
| click `NORM MAX` | rewrite the selected zone's stored WAV in place, peak-normalising to `0.89` then lifting a quiet slice to an RMS of `0.25` under that ceiling; an already-loud slice is unchanged from `STD` |
| click `SAVE` | write the whole draft once — a renamed folder moves with its document — and keep the card open clean; lit while there are unsaved edits |
| click `CANCEL` | discard the whole draft, remove any WAV staged by `+ ADD A ZONE`, restore the saved patch, and close the card |
| type in `NOTE`, hold `PREVIEW` | play the typed note name or MIDI number through the published draft while held; releasing stops it. Enter in the field does the same while held and keeps focus |
| click `CLOSE` | close the edit card and discard the draft; `Escape` and a click outside do the same, while a click on a non-control part of the card does nothing |
| click the destination key (left, under the heading) | cycle that LFO's destination: `PITCH`, `CUTOFF`, `AMP`, `PAN`, `RESO`, `ENV MOD` and `DECAY`, plus `LFO 2` on LFO 1 only — the key prints the one it is on |
| drag `RATE` | that LFO's speed |
| click the shape key (left, under the heading) | cycle that LFO's shape: `SINE`, `TRI`, `SQR`, `SAW` — the key prints the one it is on |
| drag `DEPTH` | how far that LFO moves its destination |
| drag `RETRIG` | restart this LFO every 1–64 clock steps, or `OFF` at the bottom of the sweep to run free; the count keeps going across pattern changes |
| click `ON` / `OFF` (right) | switch that LFO on or off: `ON` is lit at launch; off is dark and outputs zero modulation while the phase keeps running, and clicking back to `ON` resumes from the same point in the cycle |

**On a RE-PLAYER**

| Gesture | What it does |
|---|---|
| drag `START` | where the next note begins in the loaded sample, in seconds, clamped to its duration; dimmed and unwritable with no sample |
| click the sample heading | open the `SAMPLE` card: whole-sample waveform, start line, `START` seconds field, `LOAD`, `NORM STD`, `NORM MAX`, `CLOSE`; a click outside, `Escape` or `CLOSE` puts it away |
| drag the waveform's start line | set `START` directly in seconds, clamped to the sample's duration |
| type in the card's `START` field, press Enter or click away | set `START` in seconds from zero to the sample's end; invalid or out-of-range text is a notice |
| click `LOAD` in the sample card | open the sample browser on the sounds store (or the data directory when there is none); its `LOAD` imports the whole chosen file raw under `<data>/sounds/<name>/<name>.wav`, and the sample card reopens |
| click `NORM STD` in the sample card | rewrite the stored `<name>/<name>.wav` in place — no copy or rename — peak-normalising the whole file to `0.89` |
| click `NORM MAX` in the sample card | rewrite the stored sound in place, peak-normalising to `0.89` then lifting a quiet recording to an RMS of `0.25` under that ceiling; an already-loud recording is unchanged from `STD`; with no sample loaded the keys do nothing |
| click `REPITCH` | key tracking on or off; lit is on (the launch state), so C3 plays native speed and semitones shift speed |
| click `RESTART` | restart every new note at `START` or not; lit is on (the launch state), so unlit carries a held, advancing voice on from where it is |
| click `TAPE` / `STRETCH` | toggle pitch-preserving stretch, labelled `TAPE` while off at launch (dark) and `STRETCH` while on (lit); with `STRETCH` on duration follows the session tempo relative to the default `130` BPM while pitch stays independent — `REPITCH` on makes keys change pitch only, `REPITCH` off keeps every key at the sample's native pitch (only `TUNING`/`TRANS` move it), and duration follows tempo in either state; sampled at note-on |
| click `QUALITY` | choose how `STRETCH` stretches while it is on: `LIVE` (lit at launch, the default) is the lighter engine in use; `HI-Q` (dark) is a spectral engine whose main benefit is for strings and pads, with a performance hit (more CPU for the sounding voice; about 0.6 MB of spectral workspace reserved per sample-player voice even while `LIVE` plays, so `LIVE` does not save memory); short percussive one-shots may not benefit; with `STRETCH` off both play tape; sampled at note-on, face-only and not learnable, saved with the session, and a session written before the key existed opens on `LIVE` |

**On a CHOPPER**

| Gesture | What it does |
|---|---|
| click the mode key (`SPEED` / `STRETCH`) | switch between tape-style `SPEED` and pitch-preserving `STRETCH`; the key reads `SPEED` when off (the launch state) and `STRETCH` when on; with `STRETCH` off `SPEED` and the tempo repitch like tape, with it on they change duration at the same pitch and `TRANS`/`TUNING` shift pitch without changing duration |
| click `QUALITY` | choose how `STRETCH` stretches: `HI-Q` (dark at launch, the default) prepares Signalsmith Stretch on the UI thread for the best sound, with tape-speed fallback until ready, note-on tempo/`SPEED` and live `TUNING`/`TRANS` repitch; `LIVE` (lit) runs per-voice WSOLA in the audio callback with no pre-render or extra copy, and live tempo/`SPEED`/`TUNING`/`TRANS`/pitch-LFO changes move a slice already sounding; no effect while `STRETCH` is off; face-only and not learnable, separate from the sample players' own `QUALITY` key |
| click `SPEED`'s up/down keys | step the break's absolute playback rate through `HALF`, `NORM` and `DOUBLE`, wrapping at the ends; at the default 130 BPM `HALF` is 0.5, `NORM` 1 and `DOUBLE` 2; the session tempo scales every rate on top, so raising it repitches the break in `SPEED` mode and shortens it at the same pitch in `STRETCH` mode |
| drag `AMOUNT` | how much `REPEAT RANDOM` changes every `BARS` bars: at the left nothing moves, at the right every step re-rolls its gate and slice |
| click `NOW` | roll a fresh pattern of one-cell slice notes from the slice rows, keeping each step's accent, slide and velocity |
| click `REPEAT RANDOM` | re-chop the live pattern's slice triggers every `BARS` bars; off at launch, and turning it off commits the evolved pattern into the bank like a hand edit |
| click `BARS`'s up/down keys | step the cadence one bar at a time through `1`–`16`, wrapping at both ends; the well prints the number with `BARS` right-aligned |
| click `RESET` | put the pattern back to the whole break playing in order |
| click the break heading | open the `BREAK` card: the whole break's waveform, the `START` and `END` lines and seconds fields, `LOAD`, `BANKS` and `CLOSE`; a click outside, `Escape` or `CLOSE` puts it away |
| drag the waveform's `START` or `END` line | set that bar marker directly in seconds, clamped inside the break and to its side of the other marker |
| type in the card's `START` or `END` field, press Enter or click away | set that marker in seconds from zero to the break's duration; invalid or out-of-range text is the notice `that is not a time in seconds` |
| click `LOAD` in the break card | open the sample browser on the break door; its `LOAD` decodes the whole chosen file, normalises it to `0.89`, stores it under `<data>/breaks/<name>.wav` and reopens the break card |
| click `BANKS` in the break card | open the `BREAK BANKS` picker: a `BANK:` selector over nine bundled genre banks of eight breaks each, then `YOUR BREAKS`, with a shared `search` filter narrowing the selected genre's break names and the genre titles in the menu, `IMPORT BREAK`, `PREV`/`NEXT`, `PAGE n / m` and `CLOSE`; a click loads the break's audio, markers and default grid and marks the song unsaved |

**On the roll (a `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` or `CORGY`)**

| Gesture | What it does |
|---|---|
| on a `CHOPPER`, only the slice rows | the grid's `steps_per_bar()` rows from MIDI 36 upward, not scrolling; a step-entered note outside them is refused with `the CHOPPER's roll offers only its slice notes`, and a drag or arrow clamps onto them |
| click an empty cell | add a length-1 note at that pitch row and column, select it and make the column the selection |
| click a note | select it and make its column the selection |
| drag a note | move it by whole cells and semitones, keeping its length, inside the bar and the playable range |
| drag its right edge | resize it in whole grid cells inside the bar, from one cell to the end of the bar |
| type in `NOTE LEN` | with a note highlighted, set its exact length in cells from 1 to 65535 (it may pass the bar); Enter or leaving the field commits, invalid text or zero is a notice, one undo step |
| double-click a note | delete it and clear the selection |
| Shift+click a note | toggle its accent |
| wheel over the roll | scroll the two-octave pitch window |
| click `LEN`'s up/down keys | step the length new step-entered roll chord notes receive through the bar's allowed lengths, wrapping at the ends and clamping on a grid change |
| hold a pitch name in the gutter | preview that note while held; release to stop |
| `left` / `right` | walk the selected column |
| `up` / `down` | transpose the selected note, or the last pitch when none is selected |
| `enter` | toggle a length-1 note at the selected column and last pitch |
| `delete` / `backspace` | remove the selected note |
| MIDI or computer keys with `shift` or `STEP` (roll open) | collect a held chord at the captured column; write it once when the last note is released, then `STEP` walks once |
| `Ctrl+Z` | undo the last edit made while the roll is open; closing the roll clears the history |

When a song key is set, the roll marks the rows that belong to it: their gutter label wears the accent ink and a small
accent marker sits at the left edge of the gutter. The black-and-white row shading is unchanged, and a `CHOPPER`'s slice
rows are never marked. Choosing another key moves the marks; setting the key `OFF` removes them.

**On the timeline and its automation and clip-envelope strip**

| Gesture | What it does |
|---|---|
| wheel over the lane list | scroll the active list's rows — the song automation lanes or the clip envelopes — through every lane, not just the three that fit at once; small trackpad steps accumulate, the selected lane is brought into view when the selection changes (click, add, delete or undo) while scrolling away from it is allowed, and a slim scrollbar thumb appears at the list's right edge only when the rows overflow; the wheel over the list never scrolls the timeline bar window |
| click a device lane row | click anywhere on the row — including the device name chip at its left — to select that track, moving the top strip and the automation editor to that device and leaving the `RACK` row; a click in the bar area also moves the selected bar, a name-chip click leaves it alone, a clip click keeps selecting its placement and bar, and the note-arm and automation-arm icons only toggle their arms |
| click a lane row | select that lane by its absolute index, even after scrolling; `ON` / `OFF` toggles a song lane and `X` deletes that lane |
| click `MAX` | in either strip's header, left of `DEL PT`: raise the strip over the device lanes so the list shows about fifteen rows and the curve editor takes the full height; the device lanes and clip blocks behind it are hidden and not clickable; lit while maximised, and a second click (or closing the editor) restores the normal strip |
| click `TRACK` | in the song automation strip's header only, left of `MAX` (not in the clip-envelope header): cycle the editor's owner through every track with automation lanes in rack order, skipping tracks with none, then the `RACK` row when it has lanes, wrapping back; with fewer than two owners it does nothing; works in normal and `MAX` view, keeps `MAX` lit and the bar scroll unchanged, and selects a device track as a lane click does, emitting that device selection to the face and top strip |
| drag a face control the song is driving | while a recording pass is recording and captures that control — the track's automation arm on and `SONG` (or `CLIP` for clip envelopes) lit, or the `RACK` `AUTO` arm with `SONG` for rack targets — the hand takes over: the face follows the hand while held, each move writes the manual base and records points (`TOUCH` returns to the lane on release, `LATCH` holds the written value), and `OVERDUB`/`REPLACE` act as for a hand edit; outside recording — merely armed, unarmed track, unlit target or ordinary playback — the driven control refuses the hand and returns to the lane; this rule applies to song lanes and clip envelopes alike, and the MIX face's master fader and `GLOBAL` rack effect/EQ controls follow it too |
| click `TEMPO -` / `TEMPO +`, `shift+up` / `shift+down` or a controller tempo nudge while a `TEMPO` lane drives the playing song | outside a capturing recording pass the nudge refuses — the manual BPM and the unsaved flag stay untouched and the readout stays on the driven BPM; during a `RACK` `AUTO` + `SONG` recording pass it writes the manual BPM and records the move, and the readout still stays on the driven BPM (a nudge never latches a takeover) |
| click a lane's note icon or envelope icon | the note icon is that device's note record arm and the envelope is its automation record arm: they decide what a record pass writes for that device. These are the timeline's record arms, not the strip's `KEY LOCK` and `AUTO LOCK` keys, which are performance routing chains (the keyboard chain and the automation chain for focused MIDI mappings) and never arm recording |

**On the computer keyboard**

| Key | What it does |
|---|---|
| `A W S E D F T G Y H U J K` | play a chromatic scale, auditioning the published draft while an edit card is open and no field is focused; with `shift` or `STEP`, write the note to the selected step, and on a roll collect a held chord until the last key is released |
| `h` | on a drum device, strike the selected voice — `HIT`'s key |
| `l` / `b` / `p` | on a drum device, the low, band or high side of the selected voice's filter |
| `Z` / `X` | octave down / up, two either way |
| `space` | play / pause, same as `PLAY` / `PAUSE` |

**Knob tooltips** each end with a `Value:` line: volume as a percentage, `ALGO` as `Algorithm n of 32`, `ZONE` as
`Zone n of m` with its keys, root and level, cutoff in hertz, tuning in semitones, decay in seconds, the amp envelope's attack and release in milliseconds or seconds, its decay in seconds and sustain as a percentage, LFO rates and depths
as percentages, retrigger in steps (or Free), the `SPEED` selector as its detent (`Value: NORM`), `AMOUNT` as a percentage, the roll's `LEN` as the number of cells (`Value: 4 cells`), and the
drum/mixer dials in their own units. The octave well inside the `OCT` selector shows the pattern's current octave and is
read-only, like the `TR` transpose well.

**The deck's PANIC key** has a warning triangle and exclamation mark and stops every machine, drops held/queued notes, clears
effect tails and sets the transport to stopped immediately; nothing needs dismissing and Play starts a clean bar. `STOP`
stops in place, and a second `STOP` while already stopped rewinds the song playhead to the loop start when `LOOP` is on, or
to the song start when it is off; a third `STOP` returns from the loop start to the timeline start. `BACK`, `FWD` and `RECORD` are wired keys: they step the song playhead by a bar and arm or
end a record pass.
| `,` | step the song playhead back a bar |
| `.` | step the song playhead forward a bar |
| `R` / `F9` | record: arm, cancel or end a pass, same as `RECORD` on the deck |
| `Shift+F9` | toggle the selected device's note record arm |
| `Ctrl+Shift+F9` | toggle the selected device's automation record arm |
| `left` / `right` | move the selection one step, on either face |
| `shift+left` / `shift+right` | previous / next pattern |
| `up` / `down` | note up / down a step on an acid device; on a drum device, the previous / next voice, repeating while held |
| `shift+up` / `shift+down` | tempo, one BPM (and they repeat while held) |
| `shift+C` | clear the pattern: first press arms `CLEAR?`, second clears |
| `shift+R` | generate a random pattern now (the `NOW` key) with the focused device's density, scale and mode |
| `shift+I` | cycle the grid |
| `shift+V` | reverse the displayed device at the next bar |
| `shift+L` | toggle the sticky `LEARN` session |
| `shift+B` | open the bank browser |
| `shift+P` | toggle `STEP` mode |
| `shift+O` | toggle `ROLL`, on a roll face |
| `shift+M` | toggle `MIX`, the same as `Shift+Tab` |
| `shift+N` | toggle `REPEAT RANDOM` on the focused device |
| `Shift+Q` | toggle the timeline view and the device view |
| `Ctrl+S` | save the session |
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
| `Ctrl+T` | `SPLIT` the selected clip |
| `Ctrl+D` | `DUP` the selected clip |
| `Ctrl+M` | `MAKE UNIQUE` the selected clip |
| `Ctrl+K` | `CAPTURE` the selected bar's pattern |
| `Ctrl+G` | `PLACE` the selected pattern |
| `Ctrl+B` | `DELETE` the selected clip or automation point |
| `enter` | note on or off; on a drum device, write the selected voice into the step (`shift` accents it) |
| `backspace` | empty the step to a rest, while editing |
| `F1`, `shift+?`, or the `?` | the help card |
| `F2`, or the gear | the settings card |
| `F3`, or the caret on the selected cell | the device card |
| `Shift+Tab` | the console up or down — the same as `MIX`, and it does nothing while a card is up |
| `Ctrl+1` … `Ctrl+8` | put that device on the panel |
| `Ctrl+C` / `Ctrl+V` | copy the pattern on the panel / paste one into it |
| `Ctrl+Z` | undo the last edit made while the roll is open (cleared when the roll closes), or the last timeline edit while the timeline view is open or its bar editor is focused |
| `delete` | remove the selected timeline clip or selected automation point while the timeline view is open |
| `escape` | close the bar editor back to the timeline, the topmost card — the sample browser, the sidechain card, the effect picker, the device picker, the device card, the kit browser, the mapping card (cancelling its listen first), settings, help, the bank browser — then give up on a `LEARN` |

**The panel's own keys:** the performance band has three bordered sections — `DEVICE` on the left, `PATTERN` in the middle
and `RANDOM` on the right — on every face, in a 112 design px band above the bottom action row, with the step row and mini
roll ending ten design px above it and a drum machine's grid doing the same. On a roll face the mini preview is taller,
starting ten design px below the knob band's effect boxes so the gaps above and below it are equal; the monophonic step row
keeps its shorter band. `DEVICE` holds the patch/sample/break heading button (on faces with one) — or,
on `DRUMS`, the kit picker showing the current kit name and opening the kit browser, which is not learnable — and the
BARS-style `TR` transpose selector in its top row, and the face's own keys in its bottom row (`STRETCH`/`QUALITY`, or
`REPITCH`/`RESTART`/`STRETCH`/`QUALITY` on a RE-PLAYER; none on `DRUMS`); `PATTERN` holds `COPY` and `PASTE` in its
heading spares (and the CHOPPER's `RESET` in the third spare), the `GRID` and `OCT` selectors in its top row (`GRID`
spans the whole row on `DRUMS`, which has no `OCT`), and `SHUFFLE`, `CLEAR` and `REVERSE` in its bottom row, the shuffle's
dial face aligned to the `GRID` selector's left edge; the bordered `RANDOM` box holds `REPEAT RANDOM` and `BARS` in its top
row and `NOW`, `DENSITY` and `SCALE` in its bottom row — the `SCALE` picker a two-arrow selector wrapping sixteen scales
(or `AMOUNT` on a CHOPPER; `SWAP` and a heading-column `RESET` on `DRUMS`; `FORCE NOW` in place of the scale picker while
`KEY` is on with a song key set) — plus the per-device `KEY` toggle at the bottom-left of the heading column on the nine
scale-bearing faces (dimmed and face-inert while the song key is `OFF`), and the per-device `MONO`/`POLY` mode key
immediately right of `KEY` on the seven chord-generating faces (`POLY` unlit at launch, `MONO` lit, learnable as
the device-scoped `ROLL MODE` toggle; `ACID`, `SAMPLER`, `DRUMS` and `CHOPPER` have no mode key, and `DRUMS` and
`CHOPPER` have no `KEY` or `FORCE NOW`). Each device keeps its own
`DENSITY`, `SCALE`, mode and `KEY`, saved with it; a new device starts on `50%`, `CHROM`, `POLY` and `KEY` off. A song's
song key is shared by every device, saved with the song and set from the top band's `KEY` picker. The bottom action row is
seven keys on every face — `BANKS`, `SAVE`, `MIX`, `ROLL`, `STEP`, `LEARN`, `TIMELINE` — with `ROLL` greyed out and inert on
`ACID`, `SAMPLER` and `DRUMS`; while the timeline view is open the last key reads `DEVICE` and returns to the device view
(`Shift+Q` toggles them). The timeline's `SNAP`, `TOUCH`/`LATCH`, `LANE` and `ENV` keys open its automation lane editor and clip-envelope view, whose `MAX` key raises the strip over the device lanes; the song automation strip's header also carries a `TRACK` key that cycles the editor's owner. The `RACK` row is the rack's one global automation lane: its targets are `MASTER`, `TEMPO` (its normalised `0..=100%` value mapped linearly to `40..=300 BPM`), the rack EQ and both rack effect slots, and a `TEMPO` lane's row reads `RACK TEMPO`.
**The strip above the panel:** two rows of four slots. A filled slot is a cell — a click selects that device (in the timeline view also selecting that track and leaving the `RACK` row), its `S` solos it,
its `M` mutes it, its `KEY LOCK` and `AUTO LOCK` icon keys add it to the keyboard or automation chain, and dragging it moves it in
the rack; an empty slot reads `EMPTY SLOT` and opens the picker; `+` at the right wall adds one.

## The factory controller map

A new session ships with these eleven focused-device CCs in its performance map. Any of them — and every other face,
mixer, effect, transport and selection target — can be re-taught with `LEARN`, or replaced by one of the seven shipped
templates ([`14-midi`](14-midi.md), [`29-performance-templates`](29-performance-templates.md)).

| Control | CC |
|---|---|
| Waveform (the SAW switch) | 20 |
| Tuning | 3 |
| Cut off | 74 |
| Resonance | 71 |
| Env mod | 76 |
| Decay | 75 |
| Accent | 5 |
| Volume | 7 |
| Tempo | 72 |
| Pattern | 21 |
| Swing (`SHUFFLE`) | 73 |

The waveform has no pickup — a fader pointed at a face means that face. Everything else, the pattern selector included,
has to be reached before it takes over.

## The words the panel prints

**The strip** above the top strip is two rows of four slots: a filled one holds the device's name, a round **MIDI activity
lamp**, its `S` solo, its `M` mute, the `KEY LOCK` and `AUTO LOCK` icon keys, and the selected cell's border and caret; an
unfilled one reads `EMPTY SLOT`; `+` at the right wall adds one. The lamp is a status indicator, not a button: it lights for
about 150 ms whenever that device receives external MIDI — notes delivered to it, or a mapped controller or button note
addressed to it — and stays dark otherwise; transport playing, MIDI clock and transport bytes, internal edits and
computer-keyboard or automation activity do not light it. Mapped controller or button-note activity follows the `AUTO LOCK`
chain: with the chain empty a mapped controller or button note lights every device it targets, and with a chain set it
lights only the automation-locked devices, like `KEY LOCK` gates note delivery — an explicit `DEV n` mapping still drives
its own device, while the lamp follows the lock gate.

**The top strip** holds the volume knob and the wordmark, the settings gear and the help dot, the song name — amber while unsaved,
plain silk once written, the whole name and its state in its tooltip — the tape deck (`BACK`, `PLAY`, `PAUSE`, `STOP`, `FWD`,
`REC`, `PANIC`), the song key picker (caption `KEY`, showing `OFF` or a `ROOT MODE` key such as `C MAJ`), the tempo stepper,
and the pattern and tempo wells at the right.

| Word | Where | Meaning |
|---|---|---|
| `MAP: <template>` / `MAP: <template> + <template>` / `MAP: <template> + CUSTOM` / `MAP: CUSTOM` | `PERFORMANCE` heading | the active controller layers joined with `+` (a custom layer with bindings joins as `CUSTOM`), or a custom map |
| `FOCUS: DEVICE <name> / EFFECT <label>` | `PERFORMANCE` heading | the focused machine and effect/EQ row |
| `NOTE FOCUS ON` / `NOTE FOCUS OFF` | `PERFORMANCE` row | notes from a port whose layer asks for focus play the focused machine, or follow device filters |
| `MAPPINGS` | `PERFORMANCE` row | open the full mapping browser |
| `MAP: <template(s) or CUSTOM>` / `PORT MATCH: <match(es) or ANY>` / `NOTE FOCUS ON|OFF` / `bindings n / 256` | mapping card header | active layers, their port gates, note-focus switch and total map count |
| `ALL MAPPINGS` / `DEVICE MAPPINGS` / `PATTERN MAPPINGS` / `MIXER MAPPINGS` / `TRANSPORT MAPPINGS` | mapping card title dropdown | the section filter; choosing one filters the rows and resets the scroll |
| `SOURCE` / `INPUT` / `TARGET` | mapping card column headings | controller source, MIDI input and resolved target |
| `CUSTOM / ANY` | mapping card `SOURCE` column | a binding with no stored controller, template or port match |
| `RE-LEARN INPUT` / `CHANGE TARGET` / `DELETE` | a mapping card row | listen for a new input / close and pick a new target / remove the binding |
| `MOVE A CONTROL` / `NO BINDINGS` | mapping card | waiting for a controller / no bindings in the map or chosen section |
| `Mapped: <controller> (<input>)` | a learn-mode tooltip | the controller source(s) and inputs currently mapping that control |
| `[x] <template>` / `[ ] <template>` | `PERFORMANCE` template list | active / available shipped template (several may be active) |
| the song name's colour | after the `?` | amber: unsaved; plain silk: on disk |
| `SONG <name>` | after the `?` | the session's name; `SONG` alone when it has none |
| a notice | after the `?` | something just happened — `saved Acid 2`, `saved a copy as Acid 2`, `could not import: …` — for a few seconds, then the name returns |
| `A1` … `H8` | the pattern well | the pattern playing |
| a number | the tempo well | the tempo in BPM — the lane's driven BPM with a rectangular accent outline while a `TEMPO` lane drives the playing song, and the manual BPM otherwise |
| `OFF` or `<ROOT> MAJ` / `<ROOT> MIN` (`C MAJ`, `C# MIN`, …, `B MIN`) | the song key well | the song's key, `OFF` at launch and one of the 24 Major/Minor keys once chosen |
| `FORCE NOW` | the `RANDOM` box's bottom-right cell while `KEY` is on | snap the current pattern's notes into the song key now, keeping timing, lengths, accents, slides, velocities and rests |

**Armed keys** say what they are waiting for:

| Word | Where |
|---|---|
| `CLEAR?` | the CLEAR key, for a few seconds after the first click |
| `SURE?` | `NEW`, while the session is unsaved |
| `<name> - click again to replace` | a song row, while loading over unsaved work |
| `SURE` | the `x` on a song row, after one click |
| `PICK` | the `LEARN` key, waiting for you to click a control (and where it returns after each sticky bind) |
| `MOVE` | the `LEARN` key, waiting for the controller |
| `CONFIRM?` | `REMOVE` on a device card, after the first click |
| `CHANGING TO <KIND> CLEARS N PATTERNS` | the kind-change warning on a device card, above `CANCEL` and `CHANGE` |

**The device card.** `NAME (ENTER)`, `TYPE` (the kind's name, and the key that opens the list of all eleven kinds),
`ROLE` (`PLAY + CTRL` / `CTRL ONLY`), `PORTS` (`ALL PORTS`, then a ticked row per port),
`CHANNEL` (`CH ANY` or `1`…`16`), `COLOUR` (the theme's name, and the key that opens the list of twenty-two), `KIT` (a drum
machine's, and the name of the kit it plays), then the bottom key row: `DUPLICATE`, `REMOVE` beside it, and `CLOSE` at the
card's right end. There is no `MUTE` key on the card — mute is the strip cell's `M` and the mixer strip's `MUTE`. Each of
these keys except the `NAME` field explains itself on hover, and `REMOVE`'s hint names the machine it would take out;
`TYPE` opens the eleven kinds and warns with `CHANGING TO <KIND> CLEARS N PATTERNS` and `CANCEL` / `CHANGE` before any
pattern would be cleared.

**The picker.** `ADD DEVICE`, a row per kind (`ACID`, `DRUMS`, `SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY`, `CORGY`), and `CLOSE`; a row's hint names the kind it would add.

**The drum machine's face.** `DRUMS` is the device; its seven dials are the selected voice's — `ATTACK`, `DECAY`, `SUSTAIN`,
`RELEASE`, `CUT OFF`, `RESONANCE`, `TUNE` — with the **filter picker** beside them: a two-arrow selector wrapping `LP`,
`BP` and `HP` whose well prints the current side and the dim caption `FLT`, and whose tooltip names the `l`, `b` and `p`
keys that also pick the sides. `HIT` auditions that voice, and `SHUFFLE` sits in the `PATTERN` box's bottom row, not in the
dial row. The dials, filter picker, `HIT`, voice labels and voice
mute are teachable targets for the selected voice; while `LEARN` is choosing, a label click picks `DRUM VOICE` and a
`shift`-click picks `DRUM VOICE MUTE`. The selected voice is the lit label in the grid, and the face prints no caption
above its dials; the kit's name is in the `DEVICE` box's kit picker, on the device's hover tip (`Kit: 808`) and on the
card's `KIT` row. The
grid's sixteen rows are `KICK`, `SNR`, `RIM`, `CLAP`, `CHH`, `OHH`, `LOT`, `MID`, `HTOM`, `CRS`, `RDE`, `CWB`, `LCO`, `HCO`,
`CLV`, `SHK`, one per voice top to bottom, and one cell per step: a click strikes, `SHIFT`-click accents, a click on the
label selects the voice and `SHIFT`-click on the label mutes it. At the left of every row's label is a small **group
button** showing `OFF`, `1`, `2`, `3` or `4`: a click cycles it `OFF` to `1` to `2` to `3` to `4` and back to `OFF`, a hit
in a group chokes the other voices in the same group, and the button is not learnable. The letter that presses a control is
underlined on it — `H` on `HIT` — while the filter picker's tooltip names the `l`, `b` and `p` keys, and each of those
nine controls explains itself on hover; the group button explains itself too (ten controls in the face's help, while only
the nine teachable ones are learn targets). The drum machine has its three boxes in the band above the bottom action row: `DEVICE` holds the kit
picker and `TR`; `PATTERN` holds `COPY` and `PASTE` in the heading spares, a full-width `GRID` selector and no `OCT`, and
`SHUFFLE`, `CLEAR` and `REVERSE` in its bottom row; `RANDOM` holds `REPEAT RANDOM` and `BARS` on top, `NOW`, `DENSITY` and
`SWAP` below, and `RESET` in the heading column, with no scale picker, no mode key, no `KEY` toggle and no `FORCE NOW`. `DENSITY` is dimmed and face-inert
while `SWAP` is lit; `SWAP` and `RESET` are learnable (as `SWAP` and `SWAP RESET`), and no shipped template maps them. With
`SWAP` on, `NOW` and each `REPEAT RANDOM` cadence reshuffle the voice mapping instead of rolling hits; the mapping is
runtime state, not saved, and a song or device load resets it. `STEP` works on the drums through MIDI: a GM drum note-on
under `STEP` (or `shift`) writes its voice's hit into the selected step and its release walks while `STEP` is lit, and the
machine takes no note from the computer keyboard — a MIDI note strikes the voice at its General MIDI percussion number
([`22-the-drum-machine`](22-the-drum-machine.md#the-midi-note-map) has the table).

**The sampler's face.** `SAMPLER` is the device; its six tone dials are `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`
in the upper knob row, with one row of three effect-style boxes beneath them — **`ADSR`** first (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`),
then **`LFO1`** and **`LFO2`** — and the seventh cell is the `ZONE` selector, a recessed well painted in the normal face font with up/down keys (click it or its arrows, then
`up`/`down` cycle the zones). Each LFO box has its title in the top-left corner, its shape and destination keys on the left
under the heading, `RATE`, `DEPTH` and `RETRIG` dials across the middle, and an `ON`/`OFF` switch on the right. The shape
key prints `SINE`, `TRI`, `SQR` or `SAW`, the destination key prints `PITCH`, `CUTOFF`, `AMP`, `PAN`, `RESO`, `ENV MOD`,
`DECAY` or, on LFO 1 only, `LFO 2`, and the `RETRIG` caption prints `RETRIG OFF` or `RETRIG 4`; the shape and destination
keys are lit when off their first entry, `ON` is lit at launch and `OFF` is dark (zero modulation while the phase keeps
running), and the switches are saved with the device, old sessions opening them `ON`. The performance band below the step
row is the shared three-box one: `DEVICE` on the left holds the patch heading and the `TR` transpose selector in its top row
and the `STRETCH` key (off at launch, reading `TAPE`; lit, reading `STRETCH`) with its `QUALITY` key (`LIVE` lit at launch)
immediately right of it in its bottom row; `PATTERN` in the middle holds `COPY` and `PASTE` in its heading spares, the `GRID` and `OCT`
selectors and `SHUFFLE`, `CLEAR` and `REVERSE`; the bordered `RANDOM` box sits at the right, its top row `REPEAT RANDOM` and `BARS`
and its bottom row `NOW`, `DENSITY` and the `SCALE` picker, with the device's `KEY` toggle at the bottom-left of the
heading column (dimmed while the song key is `OFF`) and `FORCE NOW` in the scale cell while `KEY` is on. Each device keeps
its own `DENSITY`, `SCALE` and `KEY` (a sampler starts on `50%`, `CHROM` and `KEY` off); there is no `MONO`/`POLY` mode key
on this face, `REPEAT RANDOM` rolls the step line matching `NOW`, and a session written before the per-device settings
existed opens on those defaults.
On the sampler the patch's **name** —
`SAMPLER INIT` on a fresh one — sits in `DEVICE`'s top row. The
step row under them is the acid's, because a sampler plays the same `Pattern`, and the patch card is the shared bank card: the
`BANK:` selector over `TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`, `Orchestral`, `Percussion`, `Crazy`, `Forro` and `Your Patches`
when you have patches, the `search` filter row above the voice list, a row per patch with the playing one lit and a pencil on
every row, a **headphone button** at its top right whose tip reads `AUDITION` and which toggles a loop of the first sounding zone
of the patch row under the pointer, `NEW PATCH FROM A SAMPLE` in the title row, and `PREV`/`NEXT` paging with `PAGE n / m` and
`CLOSE` below; the card is as tall as the panel and shows a **window** of its list, which the wheel moves. Clicking a row picks
the patch; clicking the pencil opens the edit card, `EDIT <NAME>`: `RENAME`, `CANCEL` and `SAVE` (lit while the draft has
changes), a wheel-scrollable `ZONES` list with a row per zone (range, root and level; clicking a row selects it and writes `ZONE`),
`+ ADD A ZONE`, `DELETE ZONE` and `DELETE PATCH` (both deletes ask twice; `DELETE PATCH` is immediate), `RANGE` with
`low`/`high` `-`/`+` steppers and an `AUTO` per edge (the map always keeps each zone's root key, the nearest MIDI key to its
root, inside its own range, and duplicate roots share one slot and range), `ROOT` with `-`/`+` and `DETECT` (a root-key
warning marks the warned zone's row with `! ` and shows `! <selected warning>` or `! N ROOT WARNING(S)` in the `ZONES`
caption, and appends `warning: ...` to the status line when the mapping is created or edited), `LEVEL` with `-`/`+`, `NOTE` with a `PREVIEW` key (a note
name or MIDI number played through the draft while `PREVIEW` or Enter is held), the selected zone's drawn wave with four
handles, the handle keys `START` `END` `SUS START` `SUS END` and a `TIME` field in seconds, and `-` `+` `SNAP` `LOOP`
`RESET` `MASH` `NORM STD` `NORM MAX` `CLOSE` (which discards the draft). Every document edit is a draft until `SAVE`; the normalise
write is immediate and has no undo; `CANCEL`, `CLOSE`, `Escape` and a click
outside discard it, while a click inside the card does nothing. A factory patch's pencil exports a temporary copy into
`Your Patches` with the rename field focused on the suggested `NAME (2)`; `SAVE` lands the copy in `Your Patches`, while
`CANCEL` or `DELETE PATCH` discards it and restores the factory patch, which is never written. Edit card
keys explain themselves on hover, and `EDIT`/`RENAME`/`CANCEL`/`SAVE`/`PREVIEW` name the card's own keys. A sampler's
device card carries no `KIT` row.

**The PolySampler's face.** `POLYSAMPLER` is the fourth kind: the sampler's dials, its `ADSR` box, patch box, LFOs, `STRETCH` (reading `TAPE` while off and `STRETCH` while lit) and `QUALITY` keys, three-box performance row and
mixer strip, with a mini preview of the bar's notes in place of the step row and a **`ROLL`** key in the bottom action row.
The mini preview fills the taller band from ten design px below the knob band's effect boxes to ten design px above the
three performance boxes. `ROLL`
swaps the knob and step bands for the roll — a 24-row, two-octave pitch view of the whole bar below a compact header with
the `LEN` selector, a gutter of note names, whole-cell note blocks, a right-edge resize handle, a playhead wash and the
gestures listed above — and leaves the three performance boxes visible and interactive below it. `ROLL` and `MIX` are mutually exclusive faces; clicking the mini preview also opens the roll. A note
lasts its length in whole grid cells; notes are held past a narrower grid and counted on the `GRID` status line; `NOW`
and `REPEAT RANDOM` follow this device's `MONO`/`POLY` mode key (`POLY` unlit at launch, `MONO` lit, learnable as the
device-scoped `ROLL MODE` toggle, each device keeping its own `DENSITY`, `SCALE`, mode and `KEY`, with the mode key in the
heading column immediately right of `KEY` and `FORCE NOW` in the scale cell while `KEY` is on): in `POLY` a chord progression — 2 chords below 1/3,
4 below 2/3, then 8 up to the grid size at 100% (one chord per cell) — and in `MONO` a single-note lead line in C2–B3
(MIDI 36–59), one note per cell at most; both leave the step half alone and keep notes held past a narrower bar. Step entry needs `ROLL` open: a held chord waits for the last note to
be released and writes once at the captured column, with `LEN`'s length clipped to the bar and one walk of `STEP` if `STEP`
is on; a card, closing the roll, a device or pattern change, or focus lost cancels the pending chord. `Ctrl+Z` undoes the
last edit in the current roll session; closing the roll clears that history.

**The RE-PLAYER's face.** `RE-PLAYER` is the eighth kind: one monophonic voice over one sample, with no `ZONE` and no patch
box. The first six tone cells are `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and `ACCENT`; the seventh is the
`START` dial, in seconds (dim and unwritable with no sample). Below are the effect-style `ADSR`, `LFO1` and `LFO2` boxes with
the sampler's captions, including `RETRIG`, the shape and destination keys on the left under the heading, `RATE`, `DEPTH`
and `RETRIG` across the middle and an `ON`/`OFF` switch on the right (`ON` lit at launch). The shared three-box performance
row holds the sample heading at the left of `DEVICE`'s top row with the `TR` transpose selector to its right — `NO SAMPLE`
before a file is loaded, `MISSING` when a saved sample cannot be found or decoded, else the sample's name — and `DEVICE`'s
bottom row holds the `REPITCH`, `RESTART`, `STRETCH` and `QUALITY` toggle keys in equal cells; `REPITCH` and `RESTART` are
lit at launch, `STRETCH` starts dark (reading `TAPE` while off and `STRETCH` while lit) and `QUALITY` is `LIVE` lit.
`PATTERN` in the middle holds `COPY` and `PASTE` in its heading spares, the `GRID` and `OCT` selectors, and `SHUFFLE`, `CLEAR` and `REVERSE`, and the bordered
`RANDOM` box is at the right (`REPEAT RANDOM` and `BARS` on top, `NOW`, `DENSITY` and `SCALE` below, with the per-device `KEY` toggle at the bottom-left of the heading column, the `POLY`/`MONO` mode key immediately right of it, `POLY` unlit at launch and `MONO` lit, learnable as the device-scoped `ROLL MODE` toggle, and `FORCE NOW` in the scale cell while `KEY` is on; each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`). Clicking the heading opens the
`SAMPLE` card: a whole-sample waveform with a draggable start line, a `START` seconds field, `LOAD`, `NORM STD`, `NORM MAX` and `CLOSE`; edits apply
live, `LOAD` opens the sample browser, and invalid start text says `that is not a time in seconds`. The sample heading and
card are not learnable; `START`, `REPITCH`, `RESTART` and `STRETCH` are (the shared `STRETCH MODE` target), while the face-only `QUALITY` key is not. Its roll is the shared one (above) with the `NOTE LEN` field
and continuation marker; `REPITCH` on tracks the keyboard around C3 (MIDI 48), off plays every key at native speed, and
`RESTART` on restarts every note at `START` while off carries a held, advancing voice on from where it is. With `STRETCH`
on, duration follows the session tempo relative to the default `130` BPM — a 1/16th sample at `130` BPM stays a 1/16th at
every tempo — and the keyboard sets pitch only: `REPITCH` on changes pitch with duration still following tempo, while
`REPITCH` off keeps keys at the sample's native pitch while tempo still scales duration. `QUALITY` picks how `STRETCH`
stretches: `LIVE` (lit at launch, the lighter default in use) or `HI-Q` (dark, spectral, whose main benefit is for
strings and pads and which can have a performance hit of more CPU and reserved per-voice spectral workspace even while
`LIVE` plays); sampled at note-on, saved, and old sessions open `LIVE`.

**The CHOPPER's face.** `CHOPPER` is the ninth kind: one break cut into one section per grid step, with no `ZONE` and no
patch box. The first six tone cells are `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` and `ACCENT`; the seventh is
the `SPEED` selector, a well reading `HALF`, `NORM` or `DOUBLE` with up/down keys beside it (`NORM` at launch). Below are
the effect-style `ADSR`, `LFO1` and `LFO2` boxes with the sampler's captions, including `RETRIG`, the shape and destination
keys on the left under the heading, `RATE`, `DEPTH` and `RETRIG` across the middle and an `ON`/`OFF` switch on the right
(`ON` lit at launch). The shared three-box performance row holds the break heading at the left of `DEVICE`'s top row with
the `TR` transpose selector to its right — `NO BREAK` before a break is loaded, `MISSING` when a saved break cannot be
found or decoded, else the break's name. `DEVICE`'s bottom row holds the `SPEED`/`STRETCH` mode key at the left, then its
`QUALITY` key (`HI-Q` dark at launch; `LIVE` lit). `PATTERN` in the middle holds `COPY` and `PASTE` in the heading spares with the chopper's
`RESET` in the third spare, the `GRID` and `OCT` selectors, `SHUFFLE`, `CLEAR` and `REVERSE`; the bordered `RANDOM`
box at the right has `REPEAT RANDOM` and `BARS` in its top row and `NOW`, `DENSITY` and `AMOUNT` in its bottom row where
other faces keep the `SCALE` picker); there is no `MONO`/`POLY` mode key, `KEY` toggle or `FORCE NOW` on a CHOPPER — its slices are
not pitched and ignore the song key — its `DENSITY` launches at `50%` and is saved
with the device, and its `AMOUNT` launches at 25%. Clicking
the heading opens the `BREAK` card: a whole-break waveform with draggable `START` and `END` lines, the two seconds fields,
`LOAD`, `BANKS` and `CLOSE`; edits apply live and re-slice at once, `LOAD` opens the sample browser, and invalid marker
text says `that is not a time in seconds`. `BANKS` opens the `BREAK BANKS` picker: a `BANK:` selector over the nine
bundled genre banks `Funk`, `Hip-Hop`, `Jungle/DnB`, `Breakbeat`, `House`, `Techno`, `Dub`, `IDM` and `Rock` (eight breaks
each), then `YOUR BREAKS`, with a shared `search` filter narrowing the selected genre's break names and the genre titles in the menu, `IMPORT BREAK`, `PREV`/`NEXT`, `PAGE n / m` and `CLOSE`. The break heading, card and picker
are not learnable; `STRETCH`, `SPEED`, `REPEAT RANDOM` and `AMOUNT` are, as are both LFO boxes' six controls including the `ON`/`OFF` toggle at saved-target index 5, and so is the rest of the `RANDOM` box (`BARS`, `NOW` and `DENSITY` as the shared device-scoped targets; `REPEAT RANDOM` teaches the shared target and an older saved chopper binding still applies as `CHOPPER REPEAT`), while the face-only `QUALITY` key is not. Its
roll is the shared one (above), limited to the slice
rows; slice `i` is MIDI `36 + i` and a note plays its section without changing pitch; `SPEED` repitches the break (`HALF`
an octave down, `DOUBLE` an octave up) at note-on when the mode key reads `SPEED`, and with it on `STRETCH` they change
duration at the same pitch while `TRANS`/`TUNING` shift pitch without changing duration; the key starts as `SPEED` and is
saved with the session alongside `QUALITY` (`HI-Q` at launch, and a session saved before the key existed opens `HI-Q`).
`STRETCH` and `QUALITY` are sampled at note-on; in `HI-Q` tempo and `SPEED` are sampled at note-on too with tape-speed
fallback until a rendering is ready, while in `LIVE` tempo, `SPEED`, `TUNING`, `TRANS` and the pitch LFO follow a slice
already sounding. A `TEMPO` lane drives the HI-Q rendering while the lane is flat at the playhead; while it is moving
the attached rendering stays in place and notes whose tempo no longer matches fall back to tape speed. The sample players have their own face-only `QUALITY` key (see above): `LIVE` is the launch default and lighter engine in use, `HI-Q` is spectral with strings and pads as its main benefit and a performance hit of more CPU per sounding voice plus reserved spectral workspace per sample-player voice (~0.6 MB even while `LIVE` plays), sampled at note-on, not learnable, saved, and a session written before the key existed opens on `LIVE`; `DRUMS` is unaffected. `REPEAT RANDOM` re-chops the live pattern's slice triggers every `BARS` bars (1–16, stepped one bar at a time by its up/down keys, with `Shift+N` toggling it) using `AMOUNT` as the per-step probability on each cadence roll and playing the bars between unchanged, leaving the stored bank pattern untouched.

**The CEAZY's face.** `CEAZY` is the tenth kind: a phase-distortion poly with two lines and eight waveforms, inspired by
the Casio CZ-101/CZ-1000, with no filter, no chorus, no velocity-to-tone or velocity-to-envelope response, no aftertouch
and no key split, and a mono output. Its three tone dials are `VIB RATE`, `VIB DEPTH` and `VIB DELAY`; the next four
cells are pickers: `VIB WAVE` cycling `TRIANGLE`, `SAW UP`, `SAW DOWN` and `SQUARE`, `DCA KEY` and `DCW KEY` cycling
`0` to `9`, and `LINE` cycling `1`, `2`, `1+1'` and `1+2'` (`1` and `2` play eight voices, the paired `1+1'` and `1+2'`
four). `DCA KEY` and `DCW KEY` act on line 2 in mode `2`, otherwise line 1, and line 2's own key follow is patch-only.
Beneath are the shared `ADSR` box, the `WAVE` box (three arrow pickers `WAVE 1`, `WAVE 2`, `OCTAVE` and stacked
`RING`/`NOISE` keys, whose modulation bits are stored always and heard only in the paired modes) and the `DETUNE` box
(arrow pickers `OCT` and `NOTE`, the `FINE` dial and stacked `DOWN`/`UP` keys, applied to the second line in the paired
modes); the eight waveforms
are `SAW`, `SQUARE`, `PULSE`, `DOUBLE SINE`, `SAW PULSE`, `RESONANCE 1`, `RESONANCE 2` and `RESONANCE 3`. The shared
`ADSR` box seeds from line 1's DCA envelope: while it equals the seed both lines play their own 8-step DCA envelopes;
moving it overrides both lines' DCA envelopes until another voice is loaded, and a moved box survives save/load. The deep
8-step DCA, DCW and DCO envelopes, each line's second waveform and window, and line 2's key follow are patch-only. The
performance row has the patch heading (`CEAZY INIT` at first) and `TR` selector in `DEVICE`'s top row, no face keys in
its bottom row, and the per-device `KEY` toggle at the bottom-left of the `RANDOM` box's heading column with the
per-device `MONO`/`POLY` mode key immediately right of it like the other chord faces (and `FORCE NOW` in place of the
`SCALE` picker while `KEY` is on). Clicking the
heading opens the `CEAZY PATCH` card: `BANK: TakkaCeazy` and `IMPORT SYSEX` in the title row, then `TakkaCeazy`, the ten
bundled SynthLib banks (`Bass`, `Lead`, `Organ`, `Keys & Pluck`, `Bells & Mallets`, `Pads & Strings`, `Brass & Horns`,
`Drums & Percussion`, `Sound FX` and `User & Misc`) and imported banks, with `PREV`/`NEXT`, `PAGE n / m` and `CLOSE`.
`TakkaCeazy` is 32 original voices with `CEAZY INIT` first and `RAVE ORGAN` modelled on the CZ-101 factory preset #6
`ELEC. ORGAN`; the ten bundled banks are 232 SynthLib voices bundled under the project owner's direction as a documented
exception recorded in `rust/crates/acid-app/ceazy_banks/CREDITS.md`, not CC0 and not a Casio factory bank.
`IMPORT SYSEX` accepts 264-byte dump-to-CZ and 263-byte dump-from-CZ messages (128 logical bytes as 256 nibble bytes,
low nibble first then high, no checksum; banks are concatenated messages), rejects other manufacturers, truncated messages
and bad nibbles, stores atomically under `<data>/ceazy/<name>.json`, lands beside a taken name, and names imported voices
by position (`VOICE 01`…). The CEAZY's own dials, pickers, keys and patch card are not learnable: MIDI learn for
the Ceazy-specific controls is deferred and not yet offered, and no shipped template maps them; the shared `ADSR` box
keeps its ordinary amp-envelope targets and the shared `RANDOM` box its usual targets. Its roll is the shared one (above).

**The CORGY's face.** `CORGY` is the eleventh kind: a PCM workstation voice with two oscillators, a non-resonant
low-pass VDF, 6-stage VDF and VDA envelopes, a pitch EG and pitch/VDF modulation generators, inspired by the 1988 Korg
M1 AI-synthesis workstation (independent and not affiliated with Korg; no Korg ROM or factory data is bundled). Its six
tone dials are `CUTOFF`, `VDF EG`, `KEY TRACK`, `VEL SENS`, `P MG INT` and `V MG INT`, followed by the `MODE` selector
cycling `SINGLE` (OSC 1 alone, sixteen voices) and `DOUBLE` (OSC 2 layered, eight voices). Beneath are the shared `ADSR`
box, the `OSC` box (pickers `OSC 1`, `OSC 2` over 48 multisounds, `INTERVAL` -12..+12 semitones; keys `MONO` and
`HOLD`) and the `MOD` box (pickers `OCT 1`, `OCT 2` over `16'`/`8'`/`4'`, the `DETUNE` dial -50..+50 cents; keys
`P SYNC` and `V SYNC`). There is no `RESONANCE` control. The shared `ADSR` box seeds from OSC 1's 6-stage VDA EG: while
it equals the seed both oscillators play their own 6-stage VDA envelopes; moving it overrides both until another voice is
loaded, and a moved box survives save/load. The deep 6-stage VDF/VDA EGs, pitch EG, MG frequency/delay/waveform and
oscillator enables, VDF/VDA keyboard and velocity tracking and EG time switches, OSC 2 delay start, and
aftertouch/joystick/effects bytes are patch-only; a raw drums-mode program keeps its byte and plays as single-oscillator
OSC 1. The performance row has the patch heading (`CORGY INIT` at first) and `TR` selector in `DEVICE`'s top row, no
face keys in its bottom row, and the per-device `KEY` toggle at the bottom-left of the `RANDOM` box's heading column with
the per-device `MONO`/`POLY` mode key immediately right of it like the other chord faces (and `FORCE NOW` in place of the
`SCALE` picker while `KEY` is on).
Clicking the heading opens the `CORGY PATCH` card: `BANK: TakkaCorgy` and `IMPORT SYSEX` in the title row, then
`TakkaCorgy` (self-authored 41 programs, `CORGY INIT` first, `HOUSE ORG`, `PIANO STAB`, `STARFIELD`, `SITAR`,
`TABLA BAY`, `TABLA DAY` and `TANPURA` included, plus `RAVE PIANO`, `SOLO PIANO`, `TRIP KEYS`, `SOUL KEYS` and
`MOTOWN`) and imported banks, with `PREV`/`NEXT`, `PAGE n / m` and `CLOSE`. The 48-multisound sample bank is hybrid self-authored
procedural PCM and CC0 recordings already shipped in `kits/samples` and the `808` kit, with sources and licences in
`rust/crates/acid-app/corgy_banks/CREDITS.md`. `IMPORT SYSEX` accepts M1 `0x40` program dumps (143 raw bytes as 164
packed, 170 on the wire), `0x4C` all-program dumps (100 programs) and standard-layout `0x50` all-data dumps (extracting
the 100 programs), with Korg `0x42`/`0x19` framing and 7-in-8 packing; other manufacturers, families, functions, wrong
lengths, bad packing and non-standard all-data layouts are refused. Imports store atomically under
`<data>/corgy/<name>.json`, land beside a taken bank name, name voices from the program bytes with a unique `VOICE nn`
fallback, and never overwrite. The CORGY's own dials, pickers, keys and patch card are not learnable: MIDI learn for
the Corgy-specific controls is deferred and not yet offered, and no shipped template maps them; the shared `ADSR` box
keeps its ordinary amp-envelope targets and the shared `RANDOM` box its usual targets. Its roll is the shared one (above).

**The FM machine's face.** `FM` is the fifth kind: the six tone dials (`TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`,
`ACCENT`) and `ALGO` in the seventh cell as a recessed well painted in the normal face font with up/down keys choosing one of the thirty-two algorithms (click the well or its keys, then `up`/`down` cycle them); the tone row sits above one row of three effect-style boxes — **`ADSR`** first (`ATTACK`, `DECAY`, `SUSTAIN` and `RELEASE`), then **`LFO1`** and **`LFO2`** — whose amp envelope launches neutral (0 ms attack/release, 100 % sustain) so the DX7 envelopes stay in charge until `ATTACK`, `SUSTAIN` or `RELEASE` moves; each LFO box has its six controls (shape and destination keys on the left, `RATE`/`DEPTH`/`RETRIG` dials, `ON`/`OFF` switch on the right); the shared three-box performance row sits above the action row: `DEVICE` on the left holds the patch heading (`FM INIT` at first) and the
`TR` transpose selector in its top row (no face keys in its bottom row), `PATTERN` in the middle holds `COPY` and `PASTE` in
its heading spares, the `GRID` and `OCT` selectors, and `SHUFFLE`, `CLEAR` and `REVERSE`, and the bordered `RANDOM` box is at the right (`REPEAT RANDOM` and `BARS` on top, `NOW`, `DENSITY` and `SCALE` below, with the per-device `KEY` toggle at the bottom-left of the heading column, the `POLY`/`MONO` mode key immediately right of it, `POLY` unlit at launch and `MONO` lit, learnable as the device-scoped `ROLL MODE` toggle, and `FORCE NOW` in the scale cell while `KEY` is on; each device keeps its own `DENSITY`, `SCALE`, mode and `KEY`). Clicking
the heading opens the `FM PATCH` card: the bank selector (`BANK: TakkaAcid` at first) and `IMPORT SYSEX` in the title row,
then the shared `search` filter row above the selected bank's voices, with `PREV`/`NEXT` paging, a `PAGE n / m` readout and `CLOSE` at the foot; the filter narrows the selected bank's voices and the bank-menu titles case-insensitively, paging counts the filtered rows, changing it resets to page 1, and `NOTHING MATCHES` is drawn in an empty voice list or menu. The sampler and PolySampler `PATCH` cards, the JUNIOR, TEXZY, CEAZY and CORGY patch cards and the CHOPPER's `BREAK BANKS` picker share this filter, its paging and its empty state. The bank menu
lists `TakkaAcid`, `Master (EU/JP)`, `Keyboard & Plucked`, `Orchestral & Percussive`, `Synth, Complex & Effects`,
`Master (US)`, `Keyboard & Plucked (2)`, `Orchestral & Percussive (2)`, `Synth, Complex & Effects (2)`, then imported banks;
choosing a bank keeps the card open and resets to page 1, while choosing a voice sends `SetFmPatch` with its bank, and
`IMPORT SYSEX` opens a `.syx` file picker. When imported banks overflow the menu, the menu pages with its own `PREV`/`NEXT`,
`PAGE n / m` and wheel. There
is no `ZONE`, sample, waveform or trim control on FM. The piano roll (including its `LEN` header and wait-for-last-release
chord step entry), mini preview, `STEP` entry, `NOW`, `GRID`, copy and paste, MIDI effects and mixer strip work as on a
`POLYSAMPLER` (above). `ALGO`'s up and down keys explain themselves;
the patch heading, bank selector and card rows explain themselves as `FM PATCH`, `FM BANK` and `IMPORT SYSEX`. The eight
factory banks are CC0 1.0 Universal data credited to Yamaha Black Boxes.

**The mixer**, which `MIX` or `Shift+Tab` swaps the knobs, the performance row and the step keys for: a column per machine, then the master, then the effects
band. A strip is 322 design px tall and prints its machine's **name**, its **fader** and its **meter** on one row, **`PAN`**
beside the fader, the four send knobs in two rows of two — **`TRK1`** / **`GLB1`** over **`TRK2`** / **`GLB2`** — the tap pair
**`PRE`** / **`POST`**, **`MUTE ON`** / **`MUTE OFF`**, and **`SOLO ON`** / **`SOLO OFF`**, with the two lock keys beneath them
whose tips read `KEY LOCK` and `AUTO LOCK`. The column at the
right wall prints **`MASTER`** over its meter and its fader. The band is two effect slots and the EQ: a row's heading reads
**`TRACK`** or **`GLOBAL`** and then the kind the slot holds, and a click on it opens the picker
([`25-the-effects`](25-the-effects.md)).

**The band's rows.** Each slot column prints `TRACK <KIND>` over `GLOBAL <KIND>`, with the selected strip's name under the track
row's heading, and an inserted slot's says so: `ACID 1 (INSERT)`. A track row whose kind can both send and insert carries a routing
toggle under its `ON` key (which sits up and smaller to make room), reading `SEND` or lit `INSERT`; `GLOBAL` rows, MIDI kinds,
`PUMP`, `VOCODER` and `ROBOT` have no toggle. Whatever kind a slot holds prints its captions — three, or more over pages reached by a `1/2`
key (`AMP`'s six, the compressor's `MAKEUP`, the vocoder's `RES` and `ATTACK`) or `MUTATOR`'s nine over three pages reached by a **`1/3`** key
(`1/3`, `2/3`, `3/3`) — and its `ON` / `OFF` key — the delay adds **`FREE`** /
**`SYNC`** and **`PING`**, the compressor adds **`FAST`** / **`SLOW`**, **`SC`** and a **`1/2`** key, the vocoder adds **`SOURCE`**, **`MOD`** and a **`1/2`** key, the robot adds **`SOURCE`**, **`MOD`** and its two dials **`MIX`** and **`SHIFT`**, the mutator adds **`ENV`** / **`GATE`**, a destination key showing **`VCF`**, **`BOTH`** or **`VCA`**, and a **`1/3`** key — and the `EQ` column prints **`TRACK EQ`** and
**`GLOBAL EQ`** with **`LOW`**, **`MID`**, **`HIGH`** and **`ON`** / **`OFF`**. Hovering a heading says what the picker behind it opens
and names the kind that row holds; hovering `SC` says which track keys the slot; every control explains itself on hover
([`24-the-mixer`](24-the-mixer.md), [`25-the-effects`](25-the-effects.md)).
A MIDI row instead prints its own captions and switches: `TIME` `FDBK` `GATE` for `MIDI DELAY`, `TYPE` `SPREAD` `STRUM` with
`UP`/`DOWN` for `CHORD`, and `RATE` `GATE` `OCTAVES` with `UP`/`DOWN` and `HOLD` for `ARPEGGIATOR`, with no routing or
routing toggle or sidechain key.

**The effect picker.** `TRACK EFFECT 1` or `GLOBAL EFFECT 2` over one row per offered kind — the twelve audio kinds
`REVERB`, `DELAY`, `CHORUS`, `SHAPER`, `PHASER`, `CRUSH`, `COMPRESSOR`, `PUMP`, `AMP`, `VOCODER`, `ROBOT`, `MUTATOR`, plus `MIDI DELAY`, `CHORD`, `ARPEGGIATOR` on a pitched
track only (fifteen rows); a `GLOBAL` row and a `DRUMS` track offer the twelve audio kinds only — with the slot's current kind lit (and marked
`(INS)` when it is inserted) — and `CLOSE`. The card carries only the kinds and `CLOSE`; routing is the toggle under the track
row's `ON` key. A row's hint names the kind and what its knobs do.

**The sidechain card.** `SIDECHAIN` over `TRACK EFFECT 1` or `GLOBAL EFFECT 2`, one row per source — **`SELF`** first, then every other
track by name, the strip the band is showing left out — with the slot's current source lit, then the tap pair **`PRE`** / **`POST`** beside
`CLOSE`. A row's hint says what a track would make the slot listen to; picking one writes it and **closes** the card. The pair's hint says
what the tap does; a click writes it and **leaves the card open**, with `POST` lit for the key taken after the source's fader and `PRE` for
before it, both before the source's mute.

**The clipboard's notices**, in the same corridor as the name: `copied A1`, `pasted A1 into A2`, `the clipboard has no pattern`.

**The settings card.**

| Word | Meaning |
|---|---|
| `MAPPINGS` | open the full mapping browser |
| `TOOLTIPS ON` / `TOOLTIPS OFF` | hover help |
| `AUTOSAVE ON` / `AUTOSAVE OFF` | whether changes are written while you work (off is manual: quitting asks to save, discard or cancel, and a crash keeps a crash-recovery snapshot) |
| `MIDI IN  [+]` / `[-]` | the input list, folded / unfolded |
| `SOUND OUT  [+]` / `[-]` | the output list, folded / unfolded |
| `IN USE: <name>` | the device in use, above its list |
| `IN USE: none` | no MIDI input is open |
| `MIDI: <name>` | an input port is open |
| `MIDI: none (retrying)` | no port yet, still trying |
| `MIDI: none (gave up)` | no port, and it has stopped — `RETRY` appears beside it |
| `RETRY` | try the MIDI input again |
| `48 kHz - <device>` | the stream is healthy: rate and device name |
| `failed: <reason>` | the stream is not running, and why |
| `CLOSE` | put the card away |

**The kit browser:** `KITS`, `FACTORY`, `MY KITS`, `IMPORT`, `CLOSE`, each of the sixteen factory kits marked `- READ ONLY`,
and the row being asked about on `<name> - click again to replace`. Its `IMPORT` and `CLOSE` explain themselves on hover; a kit
row is a name and says nothing more.

**The bank browser:** `BANKS`, the search field, the chips `ALL` `SONGS` `BANKS` `RACKS` `DEMOS`, `SAVE`, `SAVE A COPY`,
`SAVE BANK`, `SAVE RACK`, `NEW`, `IMPORT`, `EXPORT`, `CLOSE`, a row per song, per bank file, per rack file and per demo, each
rowed under its kind's word — `SONG`, `BANK`, `RACK`, `DEMO` — and the `x` / `SURE` on each row of your own, of a song, of a bank
and of a rack.

The pager row under the band holds `PREV` and `NEXT` with a `PAGE n / m` readout (`PAGE 1 / 1` and both keys inert on one page); the wheel scrolls the list, and a change of chip or search returns to page 1. The shared patch and break cards add a `search` filter row above the selected bank's voices and bank menu: it narrows the selected bank's voices and the bank-menu titles case-insensitively, paging counts the filtered rows, changing it resets to page 1, and `NOTHING MATCHES` is drawn in an empty voice list or menu; the `SAMPLER` and `POLYSAMPLER` `PATCH` cards use the same card, with their banks and the pencil on every row.

**The sample browser:** a two-column modal headed `CHOOSE A SAMPLE` with the directory at the top right: a **left sidebar**
of quick-start points — `HOME`, `DATA`, and the `VOCODER` and `PATCHES` stores when they exist, with the current folder's
point lit — and the right-hand listing in the card's readable text size, holding the `..` row above the folders (`name/`) and
the audio files, `SELECTED: <name>` or `NO FILE SELECTED` beside `LOAD` and `CANCEL`. No door shows a normalise key: the
browser only imports the selected file raw, and normalisation is the explicit `NORM STD` / `NORM MAX` action in the sampler
edit card and the RE-PLAYER sample card. A file already in a patch's folder is reused by its own name;
identical audio already in that folder is reused rather than copied beside, so adding the same recording to a patch a
second time writes nothing while a second `NEW PATCH FROM A SAMPLE` lands beside as `NAME (2)`; a RE-PLAYER re-import of
identical audio reuses the same sound name and folder in place, and only different audio under a taken name lands beside
as `-2`, `-3`. A CHOPPER break import decodes the whole file, normalises it to `0.89` and stores it flat under
`<data>/breaks/<name>.wav`, reusing an identical file and landing beside as `-2` under a taken or factory name. A click on a
sidebar point or a folder walks the listing there; a click on a file loops it through the output as a preview; `LOAD` takes
the selected file, `CANCEL` or `Escape` loads nothing, and either clears the preview. The vocoder's and robot's `SAMPLE`
door, the sampler's `NEW PATCH FROM A SAMPLE` and `+ ADD A ZONE` rows, the RE-PLAYER's `LOAD` key and the CHOPPER's break
`LOAD` key all open it; the
sampler's `NEW PATCH FROM A SAMPLE` opens the new patch's edit card after the import, `+ ADD A ZONE` returns to the edit
card, the RE-PLAYER's `LOAD` reopens the sample card and the CHOPPER's reopens the break card. The vocoder door keeps its
`SELECTED` label beside `LOAD` and its
flat store; the RE-PLAYER's `LOAD` starts on the sounds store when there is one, and the CHOPPER's on its break store.

**The help card** has four sections — `STEPS`, `KEYBOARD`, `MIDI`, `NOTES`.

## The files

| Path | What it is |
|---|---|
| `$TAKKA_ACID_DATA_DIR` | the whole data directory, when that variable is set |
| `$XDG_DATA_HOME/takka-acid` | otherwise, this |
| `~/.local/share/takka-acid` | or this, when `XDG_DATA_HOME` is unset too |
| `state.json` | the session: **every device** — its kind, name, colour, ports, channel, patterns, patch, kit, swing and `RANDOM` settings (`DENSITY`, `SCALE`, mode and `KEY`) — plus the song's key, the rack's tempo, the panel's switches, the MIDI choice, the **mix** — every machine's pan, sends and reverb, and the rack's master and shared reverb — and the rack's **performance map** (active template layers or `CUSTOM`, note focus, each layer's port match and resolved bindings, with each binding's controller source). It is written in one current format; an older file missing fields loads on their defaults (per-device `RANDOM` settings default to `50%`, `CHROM`, `POLY` and `KEY` off, the song key defaults to `OFF`, and old session-wide values are not migrated) |
| `songs/<name>.json` | one file per named song; the name is the file name |
| `banks/<name>.json` | one file per saved pattern bank: its sixty-four patterns and the machine it was written from. That kind is a warning, not a check — a bank from another machine loads and plays nothing, and the status line says so |
| `kits/<name>/` | a kit: its `kit.json` and one `<VOICE>.wav` per sampled voice. The factory kits are compiled into the app and have no folder here; a kit is written when a session that plays an edited one is saved |
| `racks/<name>.json` | one file per saved rack: every machine with its patch, bank, kit, colour, routes and mix — and **no** tempo and no song name, so recalling it changes the machines and not the clock |
| `patches/<KIND>/<PATCH>/` | one folder per sampler or PolySampler patch of your own, in the folder of the device kind that owns it (`KIND` is `SAMPLER` or `POLYSAMPLER`): its `patch.json` plus a `<name>.wav` per zone, imported raw; a file already in the folder is reused by its own name and identical audio already in that folder is reused, and a different recording under the same stem lands beside as `<name>-2.wav`; picking or editing a patch the other kind made copies it into this kind's folder first, so edits, renames and deletes act on this kind's copy only, and an existing copy is never overwritten; an old flat patch folder migrates into both kind folders on first run; the edit card's `NORM STD` / `NORM MAX` rewrites the selected zone's WAV in place, with no copy |
| `sounds/<NAME>/<NAME>.wav` | the RE-PLAYER's imported samples: one mono i16 WAV per sample in a folder of its own, the whole imported file raw; the session keeps only the stored name, an identical re-import reuses the same name and folder (never `-2`), a different recording under the same name lands beside as `<NAME>-2/<NAME>-2.wav`, an old flat `<data>/sounds/<NAME>.wav` migrates into its folder on load, and the sample card's `NORM STD` / `NORM MAX` rewrites that file in place |
| `breaks/<name>.wav` | the CHOPPER's imported breaks: one mono i16 WAV per break, the whole file decoded to mono and normalised to a peak of `0.89`; a taken name (and a factory break's name) lands beside as `<name>-2`, an identical re-import reuses the name in place, and the bundled factory breaks live in the app and have no file here |
| `ceazy/<name>.json` | the CEAZY's imported user banks: one JSON bank per imported `.syx`, written atomically and named from the file stem, with a taken name landing beside as `<name> 2`; the bundled `TakkaCeazy` and ten SynthLib banks live in the app and have no file here; an imported voice carries no SysEx name and is named `VOICE 01`, `VOICE 02`, … by its position |
| `corgy/<name>.json` | the CORGY's imported user banks: one JSON bank per imported `.syx`, written atomically and named from the file stem, with a taken name landing beside as `<name> 2`; the self-authored `TakkaCorgy` bank lives in the app and has no file here; an imported voice is named from its program's 10-character name, falling back to `VOICE nn` by position with repeated names taking a numeric suffix |
| `vocoder/` | the vocoder's sample store, flat: one file per sample, reused in place when a file already there is imported again; the robot shares it; on a saved session, files in `vocoder/` that no slot in the session names are removed, named files are kept and non-store files are left alone, and the sweep reads only the session being saved |

Song, bank and rack names are trimmed, limited to 48 characters, and may not contain `/ \ : * ? " < > |` or start with a dot.

## The one flag

`takka-acid --midi-map` prints the note map — one row per note number, 21 to 108, with the keyboard's name for it, the
note the app writes and shows, and the frequency it plays — then exits. No window, no audio device.
[`17-trouble`](17-trouble.md) says when to reach for it.
