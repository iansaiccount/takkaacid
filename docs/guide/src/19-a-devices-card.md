# A device's card

`F3`, or the caret on the selected cell, opens the card for the device on the panel. A `POLYSAMPLER` has the same card as a
sampler, and an `FM` machine its own card; [`27-the-poly-sampler`](27-the-poly-sampler.md) and
[`28-the-fm-machine`](28-the-fm-machine.md) are those machines.

![The device card for ACID 1](img/device-card.png)

Everything on it is about that one device, and every row acts on it immediately:

- **`NAME (ENTER)`** — what the strip and the notices call it. Type and press `enter`. A name another device already holds
  lands as `BASS (2)`, so two cells can never read the same.
- **`TYPE`** — the kind of machine this slot is: `ACID` at first, and the key shows the kind in use. A click opens the list
  of all eleven kinds, styled like the theme list with the dot on the current one ([below](#changing-the-kind) is what a
  change carries, converts and clears).
- **`ROLE`** — `PLAY + CTRL` or `CTRL ONLY`. Controller-only is for a box of knobs on a channel of its own: it will not start
  a note just because a message arrived ([`14-midi`](14-midi.md)).
- **`PORTS`** — `ALL PORTS`, then one row per port the machine reports. Every device starts on `ALL PORTS`, so it hears
  every open input; ticking individual rows narrows it, and an unticked row is ignored even though the app has it open.
  Which ports are *open at all* is the settings card's.
- **`CHANNEL`** — `CH ANY`, or one channel of sixteen.
- **`COLOUR`** — the theme this device wears. A click opens the list of them.
- **`KIT`** — on a drum machine's card only: the name of the kit the device is playing, and a click opens the kit browser
  ([below](#the-kit)).
- **`DUPLICATE`** — a second machine of this one, carrying what the file keeps of it: the bank, the patch, the kit, the
  colour, the routing and the shuffle. The rack's performance map is shared, not copied. The copy lands last in the strip under
  a name the rack makes distinct — `ACID 1 (2)`, then `ACID 1 (3)`, and `ACID 1 (2) (2)` for a copy of a copy — and the
  panel moves to it. Eight machines is the limit, and at eight the card says so instead.
- **`REMOVE`** — takes two clicks, like `CLEAR`. The second one is the answer. It sits beside `DUPLICATE` on the bottom key
  row, with `CLOSE` at the card's right end.

The card has no mute key: mute is the strip cell's `M` and the mixer strip's `MUTE`, the same switch
([`18-a-rack-of-devices`](18-a-rack-of-devices.md), [`24-the-mixer`](24-the-mixer.md)).

**Out:** `CLOSE`, `Escape`, or a click outside the card. With a list open, a click outside or `Escape` puts the list away
first and leaves the card up; a pending kind warning gives way before the list.

## Changing the kind

`TYPE` opens a list of the eleven kinds — `ACID`, `DRUMS`, `SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`,
`RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY` — with the current one dotted, in the same style as the theme list. Clicking
the current kind closes the list and changes nothing.

Choosing another kind turns that slot into that machine in place. Its number, name, colour, route (`ROLE`, `PORTS` and
`CHANNEL`), place in the solo chain, bank selection, mix and mute stay. The sound state both kinds share travels — the
volume and mix, shuffle and random settings; the seven tone dials when both kinds have a tone stage; the LFOs when both
kinds have them; the amp envelope when both kinds have one; and the sampler's patch, zone, stretch and quality between
`SAMPLER` and `POLYSAMPLER`. What only the old kind had — its kit, its own patch, its voices and samples — is not carried:
the new kind starts from its own defaults, so changing back later cannot bring the old sound back.

Patterns follow the pattern language of the two kinds:

| Language | Kinds |
|---|---|
| steps | `ACID`, `SAMPLER` |
| notes | `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CEAZY`, `CORGY` |
| slices | `CHOPPER` |
| hits | `DRUMS` |

- **Same language** — patterns are carried verbatim, and so are the device's own song clips.
- **Steps to notes** — moving from `ACID` or `SAMPLER` to one of the roll synths converts the patterns: each sounding,
  audible step in the current bar becomes a note at its step, carrying its pitch, velocity, accent and length clipped to
  the bar (slide stays only in the step half, which is kept). The conversion never warns.
- **Empty in the old language** — a pattern with no content transfers empty, so no stale half of the old language can
  surface on the new kind.
- **Anything else** — a non-empty pattern the new kind cannot read (notes to steps, or anything to or from `DRUMS` and
  `CHOPPER`) is cleared to an empty pattern. There is no inverse conversion from notes to steps. Linked song clips follow
  their bank slot; owned song clips follow the same rule as the bank.

When something would be cleared, the card shows a warning instead of changing at once:

> `CHANGING TO <KIND> CLEARS N PATTERNS`

The count is the bank's non-empty patterns plus that device's owned song clips (`PATTERN` when the count is one), and
`CANCEL` and `CHANGE` sit underneath it: `CANCEL` goes back to the list without changing anything, and only `CHANGE`
applies the change. `Escape` or a click outside the warning puts it away without changing anything. A change that only
keeps or converts patterns, or a device with no patterns in its language, applies with no warning.

After the change the status line reads `changed <name> to <KIND>`, with `; N patterns cleared` and `; N patterns
converted` when either count is non-zero (singular `1 pattern`). The device keeps its name — `ACID 1` stays `ACID 1` after
changing to `FM`, so rename it with `NAME` if you want the name to follow. A kind change is not undoable: the song edit
undo history and the record undo are cleared when the kind changes, so an earlier snapshot cannot bring old-language
patterns back.

## The theme

![The theme list over the card](img/theme-list.png)

`COLOUR` opens a list of twenty-two themes, each row carrying a swatch of the face it would give this device. The theme in
use is the row with the dot. The list is longer than the card, so it opens over it and scrolls with the wheel; the bar on its
right edge is where you are in it. A click on a row puts the list away and repaints the device; a click anywhere else, or
`Escape`, puts the list away and leaves everything as it was.

A theme is a face and everything that has to go with it: the panel colour, the raised plates the knobs sit on, the legends
and their dimmed second weight, the lamp and its unlit state, the digits in the wells, the keycaps, and the tint the learn cue
uses. `BLACK` is the instrument's own and the one every device starts on. The other twenty-one are built from the palettes
published on [the music colour palette page](https://www.media.io/color-palette/music-color-palette.html) — the palettes are
that page's work, and the credit for them is theirs. Each theme is one row of a small table of its own — five colours and a
polarity — and a rule derives the rest of the face from them, which is why they hold the same reading rules the black face
does rather than being pictures at a fixed size. Six of them mix one of the page's colours into a face of their own, and
what the derivation makes of those five — including any face that reads badly — is this project's.

The catalogue runs from `VINYL NOIR` and `STAGE SPOTLIGHT` through `ORCHESTRAL ICE` and `AMBIENT MOSS` to `EDM LASER` and
`RETRO CASSETTE`; the list opens on the theme in use and the wheel finds the rest.

Six of the twenty-two are **light faces**: `ACOUSTIC SUNRISE`, `INDIE DUSK`, `CHOIR PASTEL`, `POP BUBBLEGUM`, `K POP CANDY`,
`STUDIO SANDALWOOD`. On a light face the lamps are dark marks rather than lights, because a lamp brighter than an already
bright face has nowhere to go.

The theme stays with the device, not with the window: put one machine on `ORCHESTRAL ICE` and the next on `AMBIENT MOSS`, and
the panel wears the selected one while each strip cell wears its own.

The cards stay black whatever the face does, the kit browser included. A card is furniture laid over the instrument, not part of it.

The theme is saved with the device: the rack comes back wearing the colours it was saved in, each machine its own.

## The kit

A drum machine's card carries one row an acid device's does not: `KIT`, with the name of the kit that device plays; the same
name is the hover line on that device's strip cell and mixer strip (`Kit: 808`) and the kit picker in the top row of the
face's `DEVICE` box. A click on either opens the kit browser — the banks card's sibling, with the kits that ship under `FACTORY`, the player's own under `MY KITS`,
and `IMPORT` and `CLOSE` along the bottom ([`22-the-drum-machine`](22-the-drum-machine.md) is the drum machine itself). A
click on a row loads that kit into the device; while the kit has edits that are not saved, the first click asks and the
second one loads, the same two-click rule as loading over an unsaved song.
The sixteen that ship — `606`, `707`, `727`, `808`, `909`, `Acoustic`, `African`, `Bahia`, `Darbuka`, `Forro`, `LinnDrum`,
`Oddity`, `RX5`, `Samba`, `Synth Perc` and `Vox` — are **read-only**, and every row of them says so. Their samples are
compiled into the app, so there is no folder to change. Editing a voice of one — a dial or the filter picker — copies the whole
kit under the first free name (`808 (2)`), once, and it is the copy that is edited from then on. The copy is written when the
session is saved, beside the name the save file keeps, so a restart comes back to the kit you made rather than to the one it
came from.

`IMPORT` copies a kit folder from anywhere on the disk into the library, under the folder's own name or beside a taken one. A
kit whose samples will not read still lands: the voices that failed are silent, the status line names the file to replace, and
putting the right WAV in the folder under that name, then loading the kit again, is the whole repair.

A kit is a folder holding one WAV per sampled voice and a `kit.json` that names them, so it can be copied, edited by hand and handed
to someone else. `kits/CREDITS.md` in this repository records where every fetched sample in the factory kits came from,
and that the fetched samples are all CC0; `Oddity` and `Forro` are self-authored synthesis rather than recordings.

## Removing a device

`REMOVE`, on the bottom key row beside `DUPLICATE`, asks twice: the first click turns the key into `CONFIRM?`, and any
other key or click disarms it. Then the device goes, its cell with it, and the panel moves to a neighbour. The last device cannot go — one machine is the minimum a rack can
hold.

Removing a device writes nothing by itself: the card is a view, the rack is the session, and the next save writes the rack as it
stands. The session is marked unsaved when you remove one, because a song is the whole rack
([`12-songs-and-demos`](12-songs-and-demos.md)).

## One card at a time

The picker (`+` on the strip) is the card painted over everything, the device card is under it, and `F1`/`F2`/`F3` each put the
others away — [`05-the-three-cards`](05-the-three-cards.md) has the whole rule, including what `Escape` gives up first.
