# A rack of devices

One window can hold **eight machines**, and the strip above the panel is the whole rack.

![Two devices, the second on FESTIVAL CITRUS](img/two-devices.png)

## The strip

![The strip: two rows of four slots, filled cells and empty slots, and the add key](img/strip.png)

The strip is **two rows of four slots** — eight slots in all — and every slot is always drawn. The devices in the rack fill
the slots first, row by row: the first four across the top row, the next four across the bottom. A filled slot is a cell, and
each cell carries:

- **its name** — `ACID 1`, `ACID 2`, or whatever you typed on the device's card;
- **a round MIDI activity lamp** — a status indicator, not a button — lighting for about 150 ms whenever that device receives
  external MIDI (a note delivered to it, or a mapped controller or button note addressed to it) and staying dark otherwise;
  transport playing, MIDI clock and transport bytes, internal edits and computer-keyboard or automation activity do not light
  it; mapped controller or button-note activity follows the `AUTO LOCK` chain: with the chain empty a mapped controller or
  button note lights every device it targets, and with a chain set it lights only the automation-locked devices, like
  `KEY LOCK` gates note delivery — an explicit `DEV n` mapping still drives its own device, while the lamp follows the lock
  gate;
- **two icon keys**, left of `S`: the keyboard lock, whose tip reads `KEY LOCK`, and the automation lock, `AUTO LOCK`, drawn as shapes rather than letters;
- **`S`**, that device's solo;
- **`M`**, that device's mute;
- **a border**, on the one cell the panel is showing, and a caret before its name — the way into that device's card.

A slot with no device is a recessed `EMPTY SLOT` cell with no keys, lamp or caret; click it to open the add-device picker. `+`
at the right wall, full height, opens the same picker.

Click a cell to put that device on the panel, or press `Ctrl+1..8`. The panel shows one device at a time; the strip is
how you know which of them you are editing before you turn anything.

**To reorder, drag a cell.** Press on a cell and move: it lifts out of the shelf, a line shows the slot it will land in, and
letting go moves it in the rack — the panel follows that machine, and the next save writes the strip in its new order. A drag
can cross between the two rows, and only a filled cell is a drop target: an empty slot never takes a machine. Nothing is
renumbered, so the bank, the kit, the colour and the routing travel with it. A drag that starts on `KEY LOCK`, `AUTO LOCK`,
`S`, `M` or on the caret is that key's, and letting go where you started asks for nothing.

**Clicking a cell is not a piano key.** It changes what you are looking at, and nothing else: the device you left keeps
playing, at its own tempo, with its own pattern.

## Adding one

`+` at the right end of the strip asks what kind of device to add — a picker opens with the kinds there are, `ACID`, `DRUMS`,
`SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY` — and a click puts the new machine last in the strip and on the
panel. [`22-the-drum-machine`](22-the-drum-machine.md) is what the second kind does, [`26-the-sampler`](26-the-sampler.md) the
third, [`27-the-poly-sampler`](27-the-poly-sampler.md) the fourth, [`28-the-fm-machine`](28-the-fm-machine.md) the fifth,
[`31-the-junior`](31-the-junior.md) the sixth, [`32-the-texzy`](32-the-texzy.md) the seventh,
[`35-the-re-player`](35-the-re-player.md) the eighth, [`36-the-chopper`](36-the-chopper.md) the ninth,
[`37-the-ceazy`](37-the-ceazy.md) the tenth and [`38-the-corgy`](38-the-corgy.md) the eleventh; they all share the
strip, the transport and the bar, and nothing else about them is the same.

Click the row and the device is there, last in the strip and on the panel. At eight devices the row greys out; the key still
answers, so a click says the rack is full rather than doing nothing.

## What a device is

Each device is a whole machine, not a subset of one:

- **its own bar of steps** — sixteen, twelve or thirty-two, at the pattern's own grid — and its own **sixty-four patterns** in
  eight banks of eight;
- its own **seven knobs** and volume;
- its own **shuffle**, its own octave transpose (`OCT` selector), its own transpose selector (`TR`) and grid selector,
  and its own `RANDOM` settings — `NOW`, `DENSITY`, `SCALE` (or the drum machine's `SWAP` and `RESET`), the `KEY` toggle
  on the nine scale-bearing kinds, and on the seven chord-generating kinds the `MONO`/`POLY` mode key;
- its own **MIDI inputs** — which of the open ports it hears, on which channel, and whether it plays notes or only answers
  controllers (that is its card's business, [`19-a-devices-card`](19-a-devices-card.md));
- its own **name**, and its own **colour**.

What they share is the clock and the sound card. `PLAY`, in the deck, starts them all, the tempo is one tempo, and a device
added while the line is running **waits for the bar**: it makes no sound until the bar the rack is in finishes, then begins on
the downbeat with every other device, so it never comes in half a bar out of step. While it waits, its step LEDs sit at the
first step until they start moving together with everyone else's. Two devices playing one pattern
therefore sound like one machine with two voices; two devices with different patterns sound like two machines playing
together.

## Mute, not stop

`M` on a cell silences that device without stopping it: the fade is 10 ms — a hundredth of a second, too short to hear as a
fade and long enough not to click — and the sequencer keeps running underneath. Unmute a bar later and it is where it would
have been. Mute is a chain, but clicked the other way round from solo and the locks: a normal click on `M` toggles only that
device's mute, muting it without changing any other muted device, or unmuting it and leaving the rest muted. A `Shift`-click on
`M` isolates that device: it mutes that device and unmutes every other muted device, or clears it when it is the only muted
one.

## Solo, not mute

`S` on a cell hears that device and silences every other one, without changing their `M` keys. Solo is a chain too: a normal
click on `S` isolates that device — it leaves just that device soloed, or clears the solo when it is the only one soloed — and a
`Shift`-click adds a device to the solo chain, or removes only that device when it is already in it. Every soloed device is heard
even when it was muted by hand; every other device is silent, and clearing solo returns every manual mute exactly as it was.
`S` is the same switch as the `SOLO` key on that device's mixer strip ([`24-the-mixer`](24-the-mixer.md)); it is a monitoring
state, not saved with the session or a rack file, and it suspends mute automation while it is on.

## Two locks

Each cell has two more icon keys left of `S`: the keyboard lock, whose tip reads `KEY LOCK`, and the automation lock,
`AUTO LOCK`. They are drawn as shapes rather than letters. Each is a chain of devices, clicked with the same rule as `S`:
a normal click on a cell's key isolates that device in the chain, or clears the chain when it is the only device
in it, and a `Shift`-click adds it to the chain, or removes only that device when it is already in it. Both keys are live
performance state, not saved with the session or a rack file. Membership follows the device number rather than its slot,
so reordering the rack keeps the chain on the same machines; removing one device drops it from both chains and leaves the
rest, while loading a rack or a song clears both chains.

**`KEY LOCK` is a chain of notes.** Every device in the keyboard chain hears every note from an open MIDI port and from
the computer keyboard, whatever cell is selected and whatever `NOTE FOCUS` says. It overrides each locked device's
`PORTS` and `CHANNEL` filters as well; only its `ROLE` still gates, so a `CTRL ONLY` machine ignores notes even when
locked. Controllers still follow the performance map, not the keyboard lock. With the chain on anything other than just
the device on the panel, the computer keyboard only auditions on every locked pitched device: the letters play them and
`Z`/`X` move every locked device's octave, a drum target ignores letter keys, and nothing is written into the selected
machine's steps or roll; a chain of just the selected device keeps step and roll editing as before
([`15-keyboard`](15-keyboard.md)). A key held when the chain, route or selection moves is released on every device it
was pressed on.

**`AUTO LOCK` pins the controller's focused mappings.** Every performance-map target whose device scope is `FOCUSED`
drives every device in the automation chain instead of the selected one: its tone knobs, its mixer strip, its
device-scoped controls and the focused track-effect row. `FOCUSED` mappings follow the chain, explicit and rack targets
do not: an explicit `DEV n` mapping stays on that device, rack and global targets stay on their own, and selection
actions still move the selected cell. Recorded song and clip automation already carries its device number and is
untouched. A lock key's own binding resolves its `FOCUSED` scope to the selected device, so a controller can still
toggle the selected device's lock while an automation chain is active.

## The theme

A device's face can be **any of twenty-two themes** — the instrument's own black, and twenty-one built from the palettes on
the music colour palette page the themes were taken from — and the card's `COLOUR` row opens the list
([`19-a-devices-card`](19-a-devices-card.md)). Put one machine on `FESTIVAL CITRUS` and the next on `BLACK` and the strip
tells them apart before you click: the cell above each device wears that device's colours, while the panel wears the selected
one's.

## What a restart keeps, and what it does not

The session file holds **every machine in the rack**: each one's patterns, patch, kit, swing, ports, channel, name, colour and
mute, plus the rack's performance map and the first MIDI port the app had open. Eight devices saved are eight devices after a
restart, in the same order and with the same names.

Two things each device forgets for itself — its `REVERSE` direction and its own transpose. Both are performance, not patch:
they are deliberately outside the file, so a restart brings every device back running forwards and in tune, and one machine
playing a semitone up never drags the others with it. A restart also forgets which device was on the panel; mutes are kept with the
session and a song, and the rack's two locks are live performance state, cleared by a restart or a rack or song load, while
removing one device drops it from both chains and leaves the rest.

A kit is sounds as well as a name. A kit that was edited — a copy of a factory kit, or one imported — has a *folder* written
beside the session when it is saved, so the samples come back with the name. A folder that has been moved or deleted is said
on the status line when the machine tries to load it, and the machine keeps the silence rather than a substitute.

## A rack of your own

The session file keeps the rack you are working on. A **rack file** keeps the machines themselves, as a preset you can recall
into any session: the `RACKS` chip on `BANKS` saves one, lists the ones you have, loads one and deletes one
([`12-songs-and-demos`](12-songs-and-demos.md#what-each-kind-of-row-does) is the row, and the strip beside it).

How the machines sit together — each one's level, where it is in the image, and how much of it goes into a reverb — is
the mixing console's: `MIX` in the bottom action row ([`24-the-mixer`](24-the-mixer.md)). A rack file carries those positions with
it, so recalling one recalls the mix as well as the machines.

Hovering a cell's name explains the cell — click to put that machine on the panel, drag to move it in the rack — and its
`S`, `M`, the `KEY LOCK` and `AUTO LOCK` keys and the caret explain themselves in the same way. On a drum machine that hover
adds a third line naming the kit it is playing, `Kit: <name>` (for example `Kit: 808`), the same name the card's `KIT` row
prints; the mixer strip's name shows the same line. The one thing a pointer can rest on that says nothing is the cell's bare
face, and the same is true of the console's strips.

A load replaces every machine in the session and leaves the song's name and the tempo alone — a rack built at 150 is heard at
whatever the song is playing when you recall it, which is what keeps eight machines on one clock. A rack recall starts every machine
unmuted, running forwards and in tune, and clears both lock chains; a song or the session keeps its mutes. And the file's name is remembered for the
session and not across a restart, so a save under a name already on disk lands beside it rather than over it.
