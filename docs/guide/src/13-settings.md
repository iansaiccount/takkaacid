# Settings

![The settings card](img/settings-card.png)

`F2`, or the gear beside the `?`, opens the settings card. It holds the three switches, the `PERFORMANCE` section,
and the two device lists folded behind their headings.

## The three switches

**`TOOLTIPS ON`** — hover help. Turn it off and the panel stops explaining itself; the switches and keys go quiet, and the
tip you were reading is gone. It is on by default. The cards answer it too: the `BANKS` card, the device card, the kit browser
and the picker each explain their own keys, and with the hints off they go quiet with the rest of the panel.

**`ECO OFF`** — the console's delay lines at two seconds instead of three and a fifth, which saves about four megabytes and
costs the longest synced `TIME` divisions, because a shorter line cannot hold them. Toggling it reopens the audio stream:
a moment of silence, once. See [`25-the-effects`](25-the-effects.md).

**`AUTOSAVE OFF`** — **saving is manual by default.** With autosave on it writes as you go: `state.json` and the open song
are written two seconds after a change without your asking. With it off, nothing is written to either file while you work, on quit, or
before New/demo/load: `SAVE` is the only thing that writes them. Closing with unsaved changes asks whether to save,
discard or cancel: **Yes** writes, **No** discards them, and **Cancel** returns to the song without closing. An unsaved
session keeps a separate crash-recovery snapshot, and after a crash the next launch asks whether to recover it. New,
demo and load actions with unsaved changes ask Save, Discard or Cancel too.

Both switches print their own state, so there is never a switch that always says `ON`.

## `PERFORMANCE  [+]`

A folded section for the rack's performance map, which can hold several controller layers. Its heading shows `MAP:
<template>` (joining active names with `+`; a custom layer with bindings joins as `CUSTOM`, so `MAP: Akai APC40 Mk1 +
CUSTOM` is one template plus an edited layer) or `MAP: CUSTOM`, and the current focus (`FOCUS: DEVICE <name> / EFFECT
<label>`). Unfold it for `NOTE FOCUS ON/OFF`, the `MAPPINGS` row, the template list, `CLEAR`, and one row per action
target with its bound input or `--`. Clicking an inactive template adds its layer (or replaces a lone custom layer); clicking an active `[x]` template
removes that layer only, so several controllers can be active at once (`CLEAR` removes every layer). `MAPPINGS` opens the
full mapping browser, with its section dropdown, `SOURCE` controller column and `RE-LEARN INPUT`, `CHANGE TARGET` and
`DELETE` for every binding; clicking an action row starts
the sticky `LEARN` session for that action; clicking it again cancels the pending pick, and `Escape` closes the card first
(a second `Escape` cancels the pending pick). The seven shipped controllers, what each binds and how to program them are in
[`29-performance-templates`](29-performance-templates.md); [`14-midi`](14-midi.md) covers the mapping browser, learn and
pickup.

## `MIDI IN  [+]`

A folded section: the heading, then the device **in use** under it on the left, and the app's words about it on the
right. The right-hand words are one of four:

- `MIDI: <name>`, or the names in a list — those ports are open.
- `MIDI: none (retrying)` — no port yet: the app tries again every two seconds, and gives up after about half a minute.
- `MIDI: none (gave up)` — it has stopped trying. A **`RETRY`** key appears next to the section while this is showing;
  pressing it starts the attempt again.
- `MIDI: off` — every row is turned off, so there is nothing to try and no `RETRY` to press.

Under it, `IN USE:` followed by the name of every port that answered, or `IN USE: none` when none has. Unfold the heading
with `[+]` and you get the ports themselves, one row each: `[x]` is a port the app is holding open and `[ ]` is one it is
not, and a click moves a row to the other state. Any number may be on at once. There is no `none` row any more: turning
every row off is what "none" now is. A port the machine has stopped reporting keeps its row, marked `(missing)`, so a
controller with its cable out can be turned off without plugging it back in. A long list scrolls.

A fresh session opens the first port the machine reports, and the session remembers the first port it had open: the next
one asks for that by name, and if it is not there it says so rather than quietly taking a different device.

This card decides which ports are **open**. What each *device* hears among them — which ports, which channel, and whether
it plays notes or only answers controllers — is on that device's card ([`19-a-devices-card`](19-a-devices-card.md)).

## `SOUND OUT  [+]`

The same shape for audio: `IN USE:` on the left, and the stream's own words on the right — `48 kHz - <device>` when it is
healthy, or `failed: …` followed by the reason when the stream has stopped. There is no `none` row here, because an audio
stream needs a device to land on.

## `CLOSE`

Bottom right, and `Escape` and a click outside the card do the same. The card has no other exit: the folds and the device
rows stay as you left them until the app closes.

[`14-midi`](14-midi.md) picks up where the `MIDI IN` list leaves off, and
[`29-performance-templates`](29-performance-templates.md) names every shipped controller template.
