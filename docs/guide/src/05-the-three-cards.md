# The cards

Five cards open over the panel — **help**, **settings**, **songs**, a device's card and a drum machine's **kit browser** —
and a sixth thing opens over them: the **picker**, the strip's `+`.

Each card dims the face behind it and swallows clicks meant for the panel, so nothing can be edited behind a card by the
pointer. While **any** card is up — help, settings, the songs card, a device's card, the kit browser, or the picker — the
editing keys are spent too, so a stray `enter` cannot change a step you cannot see. The transport keys still work: `SPACE` starts
and stops the line even with a card open.

## Help — `F1`, `shift+?`, or the `?`

![The help card](img/help-card.png)

The whole instrument's gestures, keyboard, MIDI and vocabulary on one card: which click does what to a step, which letters
play notes, which controllers are already mapped, which keys pick a device or copy a pattern.

**Out:** any click closes it, and so do `Escape`, `F1` and `shift+?`.

## Settings — `F2`, or the gear

![The settings card](img/settings-card.png)

Tooltips and autosave, then the two device lists — MIDI in and sound out — each folded to its heading, with the device in
use named under it. `MIDI IN` is which ports the app holds **open**; which of them a *device* listens on is that device's
card's business. [`13-settings`](13-settings.md) walks the card.

**Out:** `CLOSE` in the bottom-right corner, `Escape`, or a click outside the card.

## Banks — `BANKS`

![The bank browser](img/banks-card.png)

The card with the most on it: a search field, the chips `ALL` `SONGS` `BANKS` `RACKS` `DEMOS`, one list of every song, bank,
rack and demo, a pager row with `PREV`, `NEXT` and a `PAGE n / m` readout, the strip whose field and keys follow the chip,
and `NEW`, `IMPORT`, `EXPORT` and `CLOSE`. `PREV` and `NEXT` turn the list a page at a time, dimmed and inert where there
is no page in that direction (a one-page list reads `PAGE 1 / 1` with both keys inert), the wheel still scrolls a row at a
time, and a change of search or
chip puts the list back on page 1. [`12-songs-and-demos`](12-songs-and-demos.md) walks that one.

**Out:** the same as settings: the card's own close, `Escape`, or a click outside it.

## The shared patch and break card

The synth faces' patch headings (`FM`, `JUNIOR`, `TEXZY`, `CEAZY`, `CORGY`), the sampler family's `PATCH` heading (`SAMPLER`,
`POLYSAMPLER`) and the CHOPPER's `BREAK BANKS` picker open the same shared card: a title row with the bank selector and its
import key, a `search` filter field beneath the title,
the selected bank's voices (or breaks) as a paged list, and `PREV`/`NEXT`, `PAGE n / m` and `CLOSE` at the foot. Typing in
`search` narrows the selected bank's voices and the bank-menu titles, case-insensitively; the bank selector remains the way to
change which bank's voices are listed, and the current bank stays selected even if its title is filtered out. Paging counts
the filtered rows and a change of filter resets both lists to the top; clearing the field restores the full list. When
nothing matches, `NOTHING MATCHES` is drawn in the voice area and in the bank menu. The bank menu stays below the filter row,
so the field remains usable while the menu is open, and its own `PREV`/`NEXT` and `PAGE n / m` page the filtered bank
titles. On the sampler's `PATCH` card the same card adds the audition headphone, the pencil on every patch row and the
`NEW PATCH FROM A SAMPLE` import key, and its bank selector lists `TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`,
`Orchestral`, `Percussion`, `Crazy`, `Forro` and `Your Patches` when you have patches.

## A device's card — `F3`, or the caret on its cell

![A device's card](img/device-card.png)

The name, kind, role, ports, channel, colour, duplication and removal of the device **on the panel** — not the one a click
happened to pass over. [`19-a-devices-card`](19-a-devices-card.md) is that page.

**Out:** `CLOSE`, `Escape`, or a click outside the card.

## The kit browser — `KIT` on a drum machine's card

The sixteen factory kits, then the player's own, with `IMPORT` and `CLOSE`. It is opened from the kit picker in the drum
machine's `DEVICE` box or from its card's `KIT` row, and puts the card away, like every other card does. [`19-a-devices-card`](19-a-devices-card.md#the-kit) is the card's side of it
and [`22-the-drum-machine`](22-the-drum-machine.md) the machine's.

**Out:** `CLOSE`, `Escape`, or a click outside the card.

## The picker — `+` on the strip

![The picker: a row for each kind of device](img/picker.png)

What `+` opens: a row for every kind of device there is — `ACID`, `DRUMS`, `SAMPLER`, `POLYSAMPLER`, `FM`, `JUNIOR`, `TEXZY`, `RE-PLAYER`, `CHOPPER`, `CEAZY` and `CORGY`. At eight devices the row is greyed and a click
says the rack is full. It closes itself when a row is clicked.
[`18-a-rack-of-devices`](18-a-rack-of-devices.md) is that page.

## One card at a time, and which one gives way

Opening one puts the others away. `Escape` gives up on one thing at a time, in the order the cards are painted — topmost
first, so the nearest thing to your hand goes first:

1. the **picker**;
2. the **device card**;
3. the **kit browser**;
4. the **settings** card;
5. **help**;
6. the **songs** card;
7. a `LEARN` that is still waiting for a controller;
8. the mixing console, if `MIX` is up.

The console is not a card — it is a face rather than a drawer — but it is given up in the same order, as the last thing the
key gives you back ([`24-the-mixer`](24-the-mixer.md)).

So one press from the picker puts you back on the pattern, and the next one gives up on the settings card behind it. The
details are the code's, in `ui/dispatch.rs`, and the guide's version of a card — how big it is, where its keys sit — is a
picture of it rather than a description.
