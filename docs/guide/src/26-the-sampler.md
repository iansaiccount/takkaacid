# The sampler

![The sampler's face](img/sampler-face.png)

A third kind of device: a **pitched, polyphonic machine that plays recordings** through the 303's tone section. Add one with `+` on
the strip and pick `SAMPLER` ([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); what comes up is an electric piano called
`SAMPLER INIT`, playable at once. Its polyphonic sibling, **`POLYSAMPLER`**, has the same sound and a piano roll instead of the
single-note step row — [`27-the-poly-sampler`](27-the-poly-sampler.md). For the six-operator FM machine, see [`28-the-fm-machine`](28-the-fm-machine.md).

It is a 303 under the keys and a sampler over them. `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` and `TUNING` shape a piano or
a string bed exactly as they shape the acid's own oscillator — the same filter, the same filter envelope, the same accent pulse — so a
recording here does not sound sampled, it sounds *played* ([`06-the-knobs`](06-the-knobs.md) is what each dial does). What is new is
that a key picks a *recording* as well as a pitch: each patch maps the keyboard onto one to four notes of one instrument, and a note
whose key falls in a zone plays that recording at the right pitch — and, with `STRETCH` off, the matching speed. The machine's own amp envelope sits in four dials — `ATTACK`, `DECAY`, `SUSTAIN` and `RELEASE` — on a new row beneath the tone dials.

**Ten voices.** Hold a chord from a controller and every note sounds, up to ten of them together. A `SAMPLER`'s step-row line
sounds one note at a time — a new sounding step cuts the note still held — while a `POLYSAMPLER`'s roll holds many notes at
once ([`27-the-poly-sampler`](27-the-poly-sampler.md)). The eleventh note takes the voice that is quietest, and the oldest if
they tie — so a held pad cannot steal the note under a finger before it fades. The MIDI thread and the bar both feed the
same pool.


A sampler is a pitched track, so its two track slots can hold the audio effects or the three MIDI effects; its steps and
live keys feed them exactly as the 303's do ([`25-the-effects`](25-the-effects.md)).

## The patch box

The eight factory banks hold 128 patches across them, plus `Your Patches` when you have any, and the name of the one playing is
printed on the heading button in the top row of the `DEVICE` box. Click it and the shared `PATCH` card opens on the playing
patch's bank — exactly as an effect's heading opens its picker ([`25-the-effects`](25-the-effects.md) is that card). The title
row holds the **`BANK:` selector**, the **headphone button** and the **`NEW PATCH FROM A SAMPLE`** import key. The bank selector
lists `TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`, `Orchestral`, `Percussion`, `Crazy`, `Forro`, and `Your Patches` when you have
patches; each factory bank has sixteen patches, and `TakkaSampler` is the original sixteen with `SAMPLER INIT` first.

Below the title row is the shared **`search` filter field**: typing narrows the selected bank's voice rows and the bank-menu
titles, case-insensitively. The bank selector remains the way to change banks, and the current bank stays selected even if its
title is filtered out; paging counts the filtered rows, a change of filter resets both lists to the top, and clearing the field
restores the full list. When nothing matches, `NOTHING MATCHES` is drawn in the voice area and in the bank menu. The bank menu
starts below the filter row, so the field stays usable while the menu is open, and its own `PREV`/`NEXT` and `PAGE n / m`
page long title lists. The card shows one page of voice rows at a time; `PREV` and `NEXT` turn pages and the `PAGE n / m`
readout says where you are, while the wheel still scrolls a row at a time. `CLOSE` at the foot puts the card away.

**Auditioning is an opt-in headphone button.** A small headphone button sits at the top right of the card, on the title row
beside `PATCH` and left of the import key; its tip reads **`AUDITION`**. While the button is lit, the card **loops the first
sounding zone of the patch row the pointer is on through the output**, so you hear it before choosing it; moving the pointer
off the rows or a second click silences it. Closing the card — `CLOSE`, `Escape`, a click outside, or a click on a row — stops
the audition and puts the button back off. A click on a row chooses that patch. Choosing one does two things — it maps the
keyboard onto the new patch's zones, **and** it hands the six tone dials the positions the patch launches with, because a patch
is a sound and not only a set of recordings. It leaves `VOLUME`, both LFOs and the four amp-envelope dials where you put them:
those are the machine's, not the patch's.

`SAMPLER INIT` is what a new device opens on, and the one a song opens on when it names no patch.

![The sampler's patch card with its bank menu open](img/sampler-card.png)

## The tone row and ZONE

Six of the upper knob row are the 303's own dials and the seventh is the `ZONE` selector, a recessed well painted in the normal face font and
stepped with up/down keys; the tone row has been moved up a little to make room for the row of three effect boxes beneath
it, and the dial faces and the selector block share one height and caption baseline:

| Dial | What it does |
|---|---|
| `TUNING` | the whole machine a semitone either way, centred at the top |
| `CUT OFF` | the filter's corner, in the 303's positions |
| `RESONANCE` | how much the corner is emphasised |
| `ENV MOD` | how far the envelope throws the filter open on each note |
| `DECAY` | how fast the filter envelope closes after the attack |
| `ACCENT` | how much an accented step shouts |
| `ZONE` | which of the patch's zones sounds for a key that reaches none of them |

`ZONE` displays the current zone number (`01`, `02`, …) and steps one zone per click of its up or down key, wrapping at the ends: down on `01` goes to the last zone, and up on the last zone returns to `01`. A two-zone patch therefore cycles between
`01` and `02`, and a one-zone patch stays at `01`. Click the well or either key to select the selector, then the keyboard's
`up` and `down` arrows do the same. Every factory patch covers the whole keyboard, so on the sixteen there is no key it has to
answer and it is a readout; it is saved with the device, and it is the selector a zone map with a hole in it leans on.

There is no waveform switch on this face: the machine has no oscillator to shape, only the recording.

## The amp envelope

Beneath the tone row sits the machine's **amp envelope** in one full-width row of three effect-style boxes, like the three
columns of an effects band in `MIX`: **`ADSR`** first, then **`LFO1`** and **`LFO2`**. Each box is the same size as one effects row in `MIX` (312 × 56 design px).
In `ADSR`, `ATTACK`, `DECAY` and `SUSTAIN` are its three middle dials; `RELEASE` sits in the right-hand column where an effect row puts its keys:

| Dial | What it does |
|---|---|
| `ATTACK` | how long the level takes to rise from silence to full, 0 ms–2 s |
| `DECAY` | how long the level takes to fall from the attack to the sustain level, 30 ms–2 s |
| `SUSTAIN` | the level held while the key stays down, 0–100 % |
| `RELEASE` | how long the level takes to fade after the key is let go, 0 ms–2 s |

A fresh sampler launches with the old 303-style envelope: `ATTACK` 2 ms, `DECAY` about 0.13 s, `SUSTAIN` 35 % and `RELEASE`
20 ms. Old devices and songs keep that envelope, with `DECAY` seeded from the saved tone `DECAY`, so a sound made before
this row is unchanged. The tone `DECAY` now shapes the filter envelope; the amp `DECAY` shapes the level. An LFO on
`DECAY` moves both decay dials. Both belong to the machine, not the patch: a patch pick changes the six tone dials and
leaves the amp row where you put it. A one-shot recording still ends where its file ends (scaled by tempo with `STRETCH` on); a looped recording keeps sounding
through the release tail, and stopping or `PANIC` release or cut the voices the same as before.

## The ADSR and LFO boxes

![The sampler's ADSR and LFO boxes](img/sampler-lfo.png)

`ADSR`, `LFO1` and `LFO2` fill one full-width row beneath the tone dials — the same three-column row as an effects band in
`MIX`, with `ADSR` first. Each LFO box has its title inside the top-left corner, a **shape key** and a **destination key**
on the left under the heading in the effect row's spare key cells, a **`RATE`** dial, a **`DEPTH`** dial and a **`RETRIG`**
dial across the middle, and an **`ON`/`OFF` switch** in the right-hand key column like an effect's `ON` key. The shape and
destination keys print what they are set to — `PITCH`, `SINE` on a machine nobody has routed — the `RETRIG` caption prints
`RETRIG OFF` or `RETRIG 4`, the `ON`/`OFF` switch reads `ON` lit at launch and `OFF` dark when clicked off, and each control
explains itself on hover. The patch select button sits at the left of the `DEVICE` box's top row, with the `TR` transpose
selector to its right.

| Cell | What it is |
|---|---|
| the shape key (left) | a click cycles `SINE`, `TRI`, `SQR`, `SAW` |
| the destination key (left) | a click cycles the destinations this LFO can choose: `PITCH`, `CUTOFF`, `AMP`, `PAN`, `RESO`, `ENV MOD` and `DECAY`, plus `LFO 2` on LFO 1 only — the one thing this LFO moves |
| `RATE` | how fast it moves it, from a slow swell to a shimmer |
| `DEPTH` | how far it moves it, in that destination's own unit |
| `RETRIG` | restart the phase every 1–64 clock steps, or `RETRIG OFF` at the bottom of the dial to run free |
| `ON` / `OFF` | switch this LFO on or off: `ON` is lit at launch; off gives zero modulation whatever the depth or route, while the phase keeps running, so turning it back on resumes from the same point in the cycle |

At full depth `PITCH` bends ±12 semitones, `CUTOFF` sweeps ±4 octaves, `AMP` swings the level by ±0.5 and `PAN` throws the voice
across the image — which the mixer applies, because a device is mono ([`24-the-mixer`](24-the-mixer.md)). `RESO`, `ENV MOD` and `DECAY`
each move half of their knob's travel (`DECAY` moves both the tone and amp decay dials), and `LFO 2` moves half of LFO 2's `RATE` knob travel. `LFO 2` is offered on LFO 1 only: it is
LFO 1's route into the second LFO's speed, so the two LFOs can cross-modulate — a slow filter sweep under a faster tremolo that speeds
up and slows down — and LFO 2's own key cycles the seven voice and filter destinations without ever offering `LFO 2`. Both LFOs **run free** by
default: they are not retriggered by a note, so a pad and its shimmer keep their own phases, and turning `RATE` moves the shape rather than
restarting it. The shape and destination keys are lit when they are off their first entry — `PITCH` for the destination,
`SINE` for the shape — so a machine nobody has routed shows both keys dark, which is the flat LFO; the `ON`/`OFF` switch is
lit when the LFO is on.

The `RETRIG` dial makes that optional. At `OFF`, nothing changes. At `N`, from 1 to 64 clock steps, the phase restarts on step 1
and then every `N` clock steps — `RETRIG 4` resets on steps 1, 5, 9, 13 and so on. The count belongs to the LFO, not to the
pattern. A retrigger count longer than the pattern keeps going across a pattern change and can restart partway into the next pattern.
`REVERSE` still counts clock steps. Pausing delivers no clock steps; a transport start or resume arms the first reset again, so a
retriggered LFO restarts on the first resumed step (while `RETRIG OFF` simply carries on). The dial snaps to whole steps on release,
and wheel or double-click does the same; each LFO has its own dial.

Like `VOLUME`, both LFOs belong to the device and are saved with it, including each LFO's `ON`/`OFF` switch; a session
saved before the switch existed opens both on. A patch pick does not touch them.

## The performance row

Below the step row are the **same three bordered sections the 303 has** — `DEVICE`, `PATTERN` and `RANDOM` — so a button
is where your hand left it whichever machine is on the panel ([`10-performance-row`](10-performance-row.md) is what each one does):

| Control | What it does on a sampler |
|---|---|
| `OCT` selector | transposes the sampler's pattern an octave down or up — the notes are rewritten, and a save keeps them |
| `CLEAR` | empties the bar on the second click, the same two-click rule as the 303's |
| `NOW` | rolls a fresh step line from this device's `DENSITY` dial and `SCALE` picker in the `RANDOM` box — or from the song key while the device's `KEY` is on — keeping each step's accent, slide and velocity; `REPEAT RANDOM` rolls the step line too, matching `NOW` |
| `SHUFFLE` | the sampler's own swing, the same clock the 303 keeps |
| `DENSITY` / `SCALE` | the dial and arrow picker `NOW` and `REPEAT RANDOM` draw from: how full the bar is, and which of the sixteen scales it stays in; each device keeps its own values, launching on `50%` and `CHROM`. While `KEY` is on with a song key set, `SCALE` is replaced by `FORCE NOW` and the song key's root and Major/Minor scale take its place |
| `KEY` | the toggle at the bottom-left of the `RANDOM` box's heading column: dimmed and face-inert while the song key is `OFF`, lit while this sampler follows the song key; learnable as the device-scoped `KEY` toggle and saved with the device |
| `FORCE NOW` | the key that stands in the `SCALE` cell while `KEY` is on: snaps every note in the step line into the song key, keeping timing, lengths, accents, slides, velocities and rests; an in-bar rest's stored pitch snaps too, so in a key other than C even an all-rest bar can move, and the session is marked unsaved only if a pitch in the step line moved; learnable as the device-scoped `FORCE NOW` trigger |

A sampler plays the same `Pattern` the 303 does and takes notes from the same keyboard, so all of it means what it means on the acid.
The `PATTERN` box in the middle holds `COPY` and `PASTE` in its heading spares, the `GRID` and `OCT` selectors in its top
row, and `SHUFFLE`, `CLEAR` and `REVERSE` in its bottom row. The `DEVICE` box on the left holds the patch heading and the `TR`
transpose selector in its top row, with the `STRETCH` key (off at launch, reading `TAPE`; lit and reading `STRETCH` when
on) and its `QUALITY` key immediately right of it (`LIVE` lit at launch) in its bottom row. At the right sits the bordered
**`RANDOM` box**, one LFO box wide and two LFO boxes high, with `REPEAT RANDOM` and `BARS` in its top row and `NOW`,
`DENSITY` and `SCALE` in its bottom row (the scale as a two-arrow picker, with `FORCE NOW` in that cell while `KEY` is on),
and the device's `KEY` toggle at the bottom-left of the heading column. Each device keeps its own `DENSITY`, `SCALE` and
`KEY`, saved with it; a sampler has no
`MONO`/`POLY` mode key, and a session written before the per-device settings existed opens on `50%`, `CHROM` and `KEY` off. The
sampler's `ADSR`, `LFO1` and `LFO2` boxes sit in the row beneath its tone dials
([`10-performance-row`](10-performance-row.md)).

## `STRETCH` and `QUALITY`: tempo sets duration, pitch follows the keys

The `STRETCH` key sits at the left of the `DEVICE` box's bottom row. It launches off, reading `TAPE` while dark,
and clicking it toggles it (the key reads `STRETCH` and is lit when it is on) and marks the session unsaved. It is saved with the device.

- **With `STRETCH` off** (the key reads `TAPE`) the sampler plays like a tape: the keyboard's pitch and the recording's playback speed move together,
  and the session tempo does not alter the recording's read rate.
- **With `STRETCH` on** (the key reads `STRETCH`) pitch and duration are independent. The keyboard — plus `TUNING`, `TRANS`, glide and the pitch
  LFO — sets pitch without changing duration, while the **duration follows the session tempo relative to the default `130` BPM**:
  output length is the source region's span divided by `bpm / 130`, so a 1/16th sample at `130` BPM stays a 1/16th at
  every tempo; raising tempo shortens the sample at the same pitch, even for a note already sounding, and lowering it
  lengthens the sample at the same pitch.

`STRETCH` is sampled at note-on: a sounding note keeps the mode it was struck with if the key flips before the next note,
while live tempo changes and live pitch changes (glide, the pitch LFO, automated `TUNING`) continue to apply to a stretched
voice. At the launch tempo and root key a stretched note sounds the same as a tape one; `STRETCH` only decouples the two.

`STRETCH` is MIDI-learnable as one shared device-scoped target for the `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER`, labelled
`STRETCH MODE` in the mapping browser so it does not collide with the CHOPPER's key; the shipped templates do not map it.

`QUALITY` sits immediately right of `STRETCH` and chooses how `STRETCH` stretches while it is on. It launches on
**`LIVE`** (lit) and clicking it toggles to **`HI-Q`** (dark) and back, marking the session unsaved. It is saved with
the device, and a session written before the key existed opens on `LIVE`. With `STRETCH` off, both settings play the
same tape path, and a note at exact identity (root key, `130` BPM, no modulation) sounds essentially the same in
either.

- **`LIVE`** (the launch default, lit) is the lighter engine in use: WSOLA granular stretch, per sounding voice in the
  audio callback.
- **`HI-Q`** (dark) runs a spectral stretch engine — a pure-Rust Signalsmith Stretch port — per sounding voice in the
  audio callback. It is cleaner on sustained tonal and chordal material under a pitch or tempo shift, and **the main
  benefit is for strings and pads**: held notes and loops, where `LIVE` can sound granular or add sidebands. On a
  harmonic-rich test signal under stretch, `HI-Q` measured about 8–11 dB lower sideband energy than `LIVE`; at identity
  the two are essentially the same. Short percussive one-shots may not benefit, because the spectral engine's 120 ms
  frame can soften or smear a transient.

**The performance hit.** `HI-Q` can cost more CPU than `LIVE`, especially with many voices or chords: it runs a spectral
engine for every sounding voice. Its spectral workspace is also reserved per sample-player voice for the life of the
voice — about 0.6 MB per voice, roughly 6 MB for a ten-voice sampler — whether `LIVE` or `HI-Q` is selected, so `LIVE`
does not save memory; it is only the lighter choice in use. Use `LIVE` when light or dense live playing matters, and
`HI-Q` when the sound of sustained strings and pads matters more than CPU.

`QUALITY` is sampled at note-on like `STRETCH`: a sounding note keeps the quality it was struck with, and a new note
uses the current setting. It is face-only and not MIDI-learnable — no `LEARN` target, no saved-target byte and no
controller-template entry. Only `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` have this `QUALITY` key; the CHOPPER's own
key works as it always did and `DRUMS` is unaffected.

## The bar, the pattern and the keys

A sampler plays the **same `Pattern`** the 303 does, so the step row under the LFOs is the acid's own editor: click a step, drag it,
`SHIFT` for an accent, `alt` for a slide, `COPY` and `PASTE`, `REVERSE`, the `TR` transpose selector, `GRID`, the banks and the demos all work
([`08-writing-steps`](08-writing-steps.md), [`10-performance-row`](10-performance-row.md)). What a slide does is different, and it is
the whole reason this machine is built on the 303: **a `SLIDE` step glides the recording's pitch** — the tape bending between two notes — and with `STRETCH` on, that
glide bends pitch while duration follows tempo, instead of jumping to the next pitch.

On a sampler, **drag a lit step sideways** to set its note length in whole grid cells — one cell at the shortest, up to the
end of the bar — and a thin tail bar runs across the keys it holds; an acid's step row ignores sideways drags and a rest
keeps length one. The PolySampler puts those same whole-cell lengths and chords in its roll instead
([`27-the-poly-sampler`](27-the-poly-sampler.md)).

The computer keyboard plays it like the 303 ([`15-keyboard`](15-keyboard.md)), one note at a time; a MIDI controller plays the
chords ([`14-midi`](14-midi.md)). Velocity and the step's accent reach the level and the filter, as they do on the acid.

## Learning a control

The six tone dials, the four amp-envelope dials (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`), `ZONE`, the `STRETCH` toggle and both LFO boxes' six controls are learnable with `LEARN`. `RATE`, `DEPTH`, `RETRIG` and the amp dials are
dials and accept a CC only; `ZONE`, `SHAPE` and `DEST` are selectors, so a CC chooses a position and a Note cycles to the
next entry (LFO 2 destination cycles through its allowed list); the LFO `ON`/`OFF` switch is a toggle, appended after `RETRIG` at saved-target index 5, while `STRETCH` is a toggle labelled `STRETCH MODE` in the mapping browser. Each binding names this machine's explicit device target
([`14-midi`](14-midi.md)). The `QUALITY` key is face-only and not learnable. Every control in the `RANDOM` box is
learnable as a device-scoped target: `REPEAT RANDOM` is a toggle, `BARS` and `SCALE` (the sixteen scales) are selectors with pickup, `DENSITY`
is a dial with pickup, `KEY` is a toggle and `FORCE NOW` is a trigger, and `NOW` is a trigger that rolls this device's step line at once from its own `DENSITY` and
`SCALE` (or the song key while `KEY` is on), updating the face and disarming a pending `CLEAR` when this sampler is the selected device and marking the
session unsaved (an explicit binding to another device rolls it without switching focus).
The shipped templates do not map the amp-envelope dials, `STRETCH`, the LFO controls or the `RANDOM` box; teach them with `LEARN`.

## The sixteen

`TakkaSampler` holds the original sixteen patches:

| Patch | What it is for |
|---|---|
| `SAMPLER INIT` | an electric piano with the 303's launch tone: what a fresh device arrives on |
| `ORGAN PAD` | a pipe organ's soft open flute stop, held — the breathy bed, looped so a chord outlasts its file |
| `ORGAN STAB` | the same stop struck short and bright, for a chord that hits and gets out of the way |
| `STRING BED` | a bowed psaltery held: an ensemble pad, two registers an octave apart |
| `STRING PIZZ` | the same instrument plucked, the filter envelope doing the pluck |
| `FLUTE SOLO` | a recorder's sustained note, looped: the solo voice, and the one `CUTOFF` opens up |
| `MARIMBA SOFT` | soft mallets, three registers — `DECAY` is most of this patch |
| `MARIMBA HARD` | hard mallets, a brighter filter, more of everything |
| `RHODES GLASS` | the electric piano with the filter wide open: glassy, and a favourite of a `CUTOFF` LFO |
| `RHODES DIRT` | the same piano through a closed, resonant filter, the 303 doing the dirt |
| `KOTO PLUCK` | a plucked zither dying — `DECAY` and `ACCENT` own it |
| `KOTO TREM` | the same zither's recorded tremolo, so the shudder is in the sound and not in an LFO |
| `BASS FINGER` | a plucked electric bass, the sampler under a 303 line |
| `BASS SUB` | the thick one with the filter almost shut, for a line to sit on |
| `GLASS BELL` | a struck wine glass: the brightest patch in the box |
| `GLASS WASH` | a wine glass rubbed into a sustained ring, looped — the patch a `CUTOFF` LFO is for |

### The seven new banks

Each of the other seven factory banks also holds sixteen patches — six built over the same CC0 pool and `Forro` over its
self-authored forró recordings:

| Bank | What its sixteen are |
|---|---|
| `Acoustic` | pianos (`GRAND PIANO`, `PIANO SOFT`, `PIANO BRIGHT`, `UPRIGHT PIANO`), guitars (`NYLON GUITAR`, `STEEL GUITAR`, `CLASSIC GTR`), `ELECTRIC BASS`, `CONCERT HARP`, `HARPSICHORD`, `HARMONICA`, `OCARINA`, `UKULELE`, `HANG DRUM`, `TENOR SAX` and `DAN TRANH` |
| `Electronic` | FM pianos and keys, `TX CLAVISYNTH`, synth basses and leads including `BASS AND LEAD`, synth brass, strings, choir and pad, bell, fifths and `ELECTRO KIT` |
| `Vocal` | `CHOIR AAH`, `CHOIR OOH`, `VOCAL PAD`, stabs, house and trance vocals, ad-libs, whispers, breath, growls, vocal percussion, spoken word, robot voice and `CHOIR SPLIT` |
| `Orchestral` | strings full and pizzicato, solo violin, cello and cello pizzicato, contrabass, brass, flute, oboe, clarinet, bassoon, timpani and orchestral harp |
| `Percussion` | mallets, hand drums, unpitched percussion one-shots, gong and `ACOUSTIC KIT` |
| `Crazy` | glitch robot, train whistle, brick scrape, computer voices, siren, flexatone, bubbles, zap, alien, vinyl, bowed glass, didgeridoo, ocean drum, bowed cymbal and sci-fi sweep |
| `Forro` | dry-tuned accordion (`SANFONA`, `SANFONA WARM`, `SANFONA BASS`), rabeca (`RABECA`, `RABECA SOFT`), nylon guitar (`VIOLAO`, `VIOLAO DARK`), `CAVAQUINHO`, acoustic bass (`BAIXO`, `BAIXO DEEP`), forró percussion (`TRIANGULO`, `ZABUMBA`, `ZABUMBA STICK`, `PANDEIRO`), `FLAUTA` and `CORO` |

Every patch maps zones across the whole keyboard. Most are **multisamples**: `GRAND PIANO` puts a low piano recording below
middle C and a higher one above it, so each note plays a recording near its own pitch rather than stretching one file. Some are
**splits** between two different sounds: `BASS AND LEAD` plays the electric bass on keys 0–59 and the synth lead on 60–127,
and `CHOIR SPLIT` plays a looped choir up to D#5 with a short vocal stab above it. Sustained recordings such as strings,
choirs and pads loop; struck and plucked recordings are one-shots; unpitched drum hits and foley carry a nominal root where
they play at recorded speed.

## Where the sounds come from

Most recordings are **CC0** and ship inside the binary: 140 recordings from seven CC0 collections — Sonic Pi's sample set, the
Versilian Community Sample Library (VCSL), VSCO-2-CE, Meta Open Sound instruments, FreePats, Producer Space and Karoryfer 272
Merry Orks. The `Forro` bank also plays 10 self-authored forró synthesis recordings — `sanfona-low`, `sanfona-high`,
`rabeca-low`, `rabeca-high`, `cavaquinho-mid`, `baixo-pizz`, `triangle-open`, `zabumba-low`, `zabumba-stick` and
`pandeiro-open` — 150 recordings in all, original synthesis generated deterministically by `src/forro_kit.rs` and
`src/forro_samples.rs` rather than fetched from any collection. Each patch maps one to four of them onto the keyboard, and the
factory banks reuse recordings freely where a different tone launch or zone layout makes another patch.

Each recording's root — the note it was played at — is *measured* from the file rather than read off its name, because the libraries
number their octaves differently and a glass is a little off equal temperament. A root a semitone out is a machine that is out of
tune in every key it answers, which is why the app's own tests re-measure every file at the root its zones play it at. An
unpitched one-shot has no repeat to check: its root is only the key where it plays at natural speed.

`rust/crates/acid-app/kits/CREDITS.md` in the repository names every file, the recording it is, its root, source page and licence,
and `refresh.py` beside it is the script that fetched, shaped and wrote that page — so a credit and the bytes cannot disagree.
The `forro` kit and the ten forró pool recordings are original synthesis written in this repository rather than fetched
recordings, and that page records them as such.
Nothing here is merely "royalty-free": a bundled sample is redistributed inside the app, which is a different right. One-shot
recordings are shaped to start and end at silence — a 1 ms fade in and a 120 ms fade out, or a trim at natural silence — while
looped recordings are cut zero-crossing to zero-crossing and blended at the wrap; sample voices also hold a 2 ms de-click floor
even when `ATTACK` and `RELEASE` are at zero, so a hard attack cannot step off a recording's edge.

## Your own samples

The eight factory banks are the box it arrives with. `NEW PATCH FROM A SAMPLE` on the patch card puts your own recordings in it: each
import becomes a patch named after the file, and an import onto one of yours adds another note to the same patch — a
multisample, so a piano you recorded at three octaves plays in tune across the keyboard instead of stretching one file.
A factory patch itself cannot take a zone: the factory banks are part of the app, though the pencil can copy one into `Your Patches`
for editing.

`NEW PATCH FROM A SAMPLE` opens the **sample browser** (`CHOOSE A SAMPLE`) — the same modal the vocoder's `SAMPLE` door
opens ([`33-the-vocoder`](33-the-vocoder.md)). It starts on your patches folder when there is one and the data directory
otherwise. A **left sidebar** lists the quick-start points — `HOME`, `DATA`, and the `VOCODER` and `PATCHES` stores when
they exist — and a click on one navigates the listing there; the point the listing is already on is lit. The right-hand
listing is drawn in the card's readable text size and holds a `..` row for the folder above, then the folders and the WAV,
MP3, FLAC, OGG and M4A files of that directory, folders first with a trailing `/` and then files, each sorted by name. A
click on a folder, or on `..`, walks the listing there; a click on a file selects it and **loops it through the output** so
you hear it before you pick it. The footer reads
`SELECTED: <name>` or `NO FILE SELECTED` beside `LOAD` and `CANCEL`: `LOAD` is lit only for a selected file and imports
that file, while `CANCEL`, `Escape` or a click outside imports nothing; either clears the preview. A file that will not
preview says `could not preview <name>: …` on the status line and plays nothing.

On a sampler door the footer holds `SELECTED: <name>` or `NO FILE SELECTED` beside `LOAD` and `CANCEL`, with no
normalise key: **import is raw**, with no gain applied, so a quiet recording lands at its original level and the
normalise action is yours to take in the edit card afterwards; the **edit card opens on the new patch** after a `LOAD`.
A file already in that patch's folder is reused by its own name, and identical audio already in that same folder is reused
rather than copied beside, so adding the same recording to a patch a second time writes nothing; a second
`NEW PATCH FROM A SAMPLE` lands beside as `NAME (2)`; only a different recording under the same stem lands beside as
`<name>-2.wav`. The vocoder's door ([`33-the-vocoder`](33-the-vocoder.md)) opens the same browser and keeps its
`SELECTED: <name>` label beside `LOAD` and `CANCEL`.

**The file can be a WAV, an MP3, a FLAC, an OGG or an M4A.** OGG carries Vorbis audio and M4A carries AAC. A compressed one is decoded once at import and written into the patch's folder
as a WAV, so a patch is a folder of WAVs whatever you handed it — and the machine itself has never seen the compressed file at
all. An MP3's own encoder delay never reaches it either: the attack trim that cuts the room before the sound takes that with
it.

**You do not set the key ranges.** You give it files, and it puts each one on the note it is actually sounding — it
measures the recording rather than reading the file's name — and then splits the keyboard between neighbouring notes at
the point halfway between them in pitch. Import a note at A2, another at A3 and another at A4, and you have a three-note
map with no gaps: every key plays something, and the boundaries sit where the two nearest roots are equally far apart.
Each zone's key range always keeps the nearest MIDI key to its root — `hz_to_midi(root_hz)` rounded to a whole key — so a
G2-rooted zone plays the recording at its recorded speed on G2, and the split boundaries never move below a zone's own
root key or above the next distinct-root zone's root key. A
file it cannot hear a pitch in — a drum, a noise sweep, a chord with no one note under it — lands on middle C and says
so, and you can import it again if you wanted it elsewhere. A chord that *does* have a bass note under its louder ones is
rooted on that note: the root is the key that plays the file at the speed it was recorded at, and a patch rooted two
octaves above its bass would drag every key below it down with it.

**Some files loop and some play out.** A recording still sounding when it ends — a held pad, a bowed string — is given a
sustain loop cut from one rising zero crossing to another, so a chord outlasts the file; one that has died away by its end —
a pluck, a stab, a kick — plays out. The **whole recording** is kept in the patch's WAV, and the import records the region
and loop it chose as numbers in the document, so the trim can be moved later (`### Editing a patch of your own`). A loop's seam is a
10 ms crossfade at the wrap, applied where the playback wraps rather than baked into the file — so
a loop point you move is still a wave. The notice says which it decided when the file lands.
A loop that starts at the very first sample of the file has no material before it to blend into, so its start is the
wave's own.

The status line says what landed, in the same voice as the kit browser: `IMPORTED PIANO - 1 ZONES, ROOTED A3, LOOPED`, or
`ADDED TO PIANO - 2 ZONES, ROOTED C4, ONE SHOT` when it joined a patch you already had. A file it could not read at all
names itself and says why: `could not import PIANO.WAV: is not a WAV, MP3, FLAC, OGG or M4A file this build can read`.

Your patches live under the folder of the device kind that owns them, one folder each beside your kits: a `patch.json`
and its WAVs. A `SAMPLER`'s own patches are at `<data>/patches/SAMPLER/<PATCH>/`, and a `POLYSAMPLER`'s at
`<data>/patches/POLYSAMPLER/<PATCH>/`. The patch card lists the custom patch names from both kind folders once each, and
the kind you are using wins when both have a patch of the same name. Picking a patch made by the other kind, or opening
its edit card, copies it into this kind's folder first — the whole folder, document and WAVs; a copy already in that
folder is left alone and never overwritten. The copy belongs to this kind, so an edit, a rename or a delete acts on this
kind's copy only and leaves the other kind's copy and its devices untouched. An old flat patch folder is migrated into
both kind folders the first time the app runs, and a kind folder that already holds that name keeps its own copy. The
session file holds the patch's **name** and nothing else, exactly as it holds a kit's — so a song and its patches travel
together when you copy the folder. If a folder goes, the machine **keeps the silence rather than substituting a sound**,
says so on the status line, and keeps the name, so putting the folder back brings the patch back. The heading keeps that
count as well — `MY PIANO (1 MISSING)` — for as long as the hole is there, because the notice clears in three seconds and
a patch with a missing file does not.

**The pencil edits every patch.** The patch card is for picking: every row — factory or your own — carries a small pencil at
the right edge. Clicking the row still picks the patch; clicking the pencil on one of your own makes it the playing patch and
opens one edit card, `EDIT <NAME>`, with everything the patch owns in one place. Clicking the pencil on a factory patch
exports a temporary copy into `Your Patches` first: the copy is suggested as `NAME (2)` (the next free number if that name is
taken) and the edit card opens on it with the rename field focused on that suggested name, so you can type your own name
before `SAVE`. `SAVE` moves the copy into `Your Patches` under its name and marks the session unsaved; `CANCEL` or
`DELETE PATCH` on a pending copy discards it and restores the factory patch, leaving nothing in `Your Patches`. The factory
patches themselves are immutable: they stay part of the app and are never written.

### Editing a patch of your own

The edit card is the one place a patch of yours changes:

![The edit card on a patch with two zones](img/sampler-edit.png)

- `RENAME` swaps the title for a text field holding the patch's name. Enter, or clicking elsewhere in the card, folds it
  into the draft (clicking outside discards the whole draft); the
  name folds through the same upper-case ASCII rule the import uses, so a case-only change is a no-op, a blank, unprintable
  or factory name is refused with a notice and the old name stays, and a name already taken lands beside it as `MY PIANO (2)`.
  On a factory copy the rename field is already focused on the suggested `NAME (2)` when the card opens, so you can name the
  copy before its first `SAVE`.
  The folder and its `patch.json` move together on `SAVE`, and every device of that kind that named the old patch follows
  it. A song file
  that stores the old name is your document and is not rewritten: re-pick the patch and save the song.
- `ZONES` lists the patch's zones in document order — each row shows its number, its effective key range, its root and its
  level — in a wheel-scrollable window; clicking a row selects that zone for the controls below and writes the same `ZONE`
  value the face's seventh cell reads, so the selector and the card cannot name different zones. A zone whose root key
  cannot play it has its row prefixed `! `, and the `ZONES` caption prints `! ` followed by the selected zone's warning text —
  `ZONE 2 ROOT A3 SHARED WITH ZONE 1`, `ZONE 2 ROOT OUTSIDE KEYBOARD` or `ZONE 2 ROOT A3 OUTSIDE ITS RANGE` — or
  `! N ROOT WARNING` / `! N ROOT WARNINGS` when the selected zone is clean and another zone is warned.
- `+ ADD A ZONE` opens the sample browser (`CHOOSE A SAMPLE`) for another recording, adds it as a new zone in
  the draft and re-lays the map from the roots; its WAV is staged in the folder until `SAVE`, `CANCEL` removes only a
  file the add created (a reused file is left alone), and the edit card returns on the draft after the import.
  `DELETE ZONE` takes two clicks and removes the selected zone from the draft only: the WAV stays in the folder, because
  another zone may share it (re-adding the same recording reuses it; only different audio lands beside as `name-2.wav`).
  A patch may drop to zero zones
  — it is silent, and `+ ADD A ZONE` is still there.
- `DELETE PATCH` takes two clicks and deletes this kind's copy and its whole folder at once, taking it off the devices of
  that kind that were playing it; it is the one action that does not wait for `SAVE`. On a pending factory copy it discards the
  draft instead, leaving the factory patch untouched.
- `RANGE` shows the effective `low` and `high` keys of the selected zone, read from the compiled patch. Each edge has its
  own `-` and `+` one-key steppers and its own `AUTO`. The map stays a gapless partition of the keyboard, and duplicate roots share one slot and one range.
  Editing `high` moves that pitch slot's upper boundary; editing `low` moves the previous pitch slot's upper boundary, so
  the two zones keep sharing one edge. Every range override and auto boundary is clamped to keep each distinct-root zone's
  root key — the nearest MIDI key to its root — inside its own range, and an override is clamped so every zone keeps at
  least one key; the first zone's low is fixed at 0, the last zone's high at 127, and `AUTO` returns that one edge to the
  geometric midpoint without disturbing the other edge's override. A hand-edited document with crossing overrides is clamped
  the same way on load, never a backwards range. Duplicate roots share one slot and one range, so the later duplicate can
  never reach its own root key and warns `ZONE n ROOT <note> SHARED WITH ZONE m` naming the first zone in document order;
  a root outside the keyboard warns `ZONE n ROOT OUTSIDE KEYBOARD`.
- `ROOT` `-`/`+` moves the selected zone's root a semitone (keeping the measured cents) and re-lays the auto map from the
  roots while keeping the split overrides; `LEVEL` `-`/`+` steps its level by five percent between 0 and 100%. A root
  change that produces a warning appends it to the status-line notice as `warning: <texts joined by "; ">`.
- `DETECT` sits beside `ROOT -`/`ROOT +` and re-measures the selected zone's root from its current playback region — the
  trimmed `start..end` region, not the whole file — setting the draft's root and re-laying the key ranges. Nothing is
  written until `SAVE`, and `CANCEL` discards it like any other draft edit. If the region has no pitch, the root is left
  unchanged and the status line says `no pitch found in ZONE N; root unchanged`; a hit reports
  `detected ZONE N root <note> <hz> Hz`, and a warning produced by the new mapping is appended as `warning: ...`.
- Creating or editing a mapping — import, adding a zone, a range or root edit, or `DETECT` — appends any root-key warnings
  to its status-line notice as `warning: ...`, with multiple warnings joined by `; `. The edit card's `! ` row marker and
  `ZONES` caption warning stay visible for as long as the warned mapping is open and playing, not just for the notice's
  few seconds.
- The drawn wave below is the selected zone's **whole recording**, drawn as a shape, not a picture. Four handles mark the
  region's **start**, **end**, **sustain start** and **sustain end**; the keys below it — `START`, `END`, `SUS START`,
  `SUS END` — select one (the selected key is lit), so an overlapping sustain handle can be picked without guessing. Drag
  the selected handle on the wave, or use `-` / `+`, which step by one period of the note the file was measured at, and
  `SNAP`, which moves the selected handle to the nearest rising zero crossing within a period. The `TIME` field beside
  them shows the selected handle's time in seconds: type a value and press Enter or click away to move that handle
  exactly (invalid text is refused with a notice). The sustain loop is independent of the playback start and end: it can
  begin at the playback end and run to the end of the sample. `LOOP` turns the sustain loop on and off; turning it off and
  on again while the card stays open keeps the pair, and the sustain keys work only while it is on. `MASH` rolls a new
  random start and end and may turn the sustain loop on or off, keeping a substantial span that begins in the body so the
  sample still sounds rather than landing on just the tail. `RESET` restores the region the import recorded from the whole file,
  even after you closed the card. `NORM STD` and `NORM MAX` normalise the selected zone's stored WAV **in place** — the
  same file path, rewritten atomically, with no copy and no rename: `STD` peak-normalises the kept ten-second slice to
  `0.89`, while `MAX` peak-normalises to `0.89` and then lifts a quiet body to an RMS of `0.25` under that ceiling, so an
  already-loud slice is unchanged from `STD`. The write is immediate and has no undo; `CANCEL` restores the document's
  edits but the normalised WAV stays normalised on disk. `CLOSE` puts the card away; `Escape` and a
  click outside do the same, while a click on a non-control part of the card does nothing.
- Every document edit in this card — `RENAME`, zone add/remove, range, root, level and trim — is held in a **draft**: the machine
  plays the draft so you hear it, and nothing is written until `SAVE`. `SAVE` is lit while the draft has changes; pressing
  it writes `patch.json` once (moving a renamed folder with it), keeps the card open and turns clean. `CANCEL`, `CLOSE`,
  `Escape` and a click outside throw the whole draft away, removing any staged WAV and restoring the saved patch; a click
  on a non-control part of the card does nothing, and closing the card discards without asking. `DELETE PATCH` is the one
  immediate action.
- The `NOTE` field takes a note name (`C3`, `A#2`, `Db4`) or a MIDI number (`0`…`127`), and `PREVIEW` — or Enter in the
  field — plays that note through the published draft for as long as it is held; releasing stops it. Enter keeps focus in
  the field so you can preview and keep typing. The computer keyboard also auditions the draft while the card is open and
  no text field has focus. Text that is not a note is refused with a notice and plays nothing.
- It is not a change to the WAV: re-importing the same recording starts from the import's own region and does not inherit a
  trim.

Two limits worth knowing. A file longer than ten seconds is cut at ten when it is imported, and the edit card's
`NORM STD` / `NORM MAX` acts on that kept ten-second slice, never on the cut tail; a recording whose
fundamental is above about three kilohertz is measured an octave low — the notice names the note it heard, so a patch
that plays a twelfth out is one that was measured above the app's reach.
