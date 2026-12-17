# MIDI

takka-acid listens to one MIDI input, or to several at once. Each plays notes, and the rack has one **performance map**
that can be taught to drive the face, mixer, effects, transport and selection. Seven shipped controller layouts can fill
that map in one click ([`29-performance-templates`](29-performance-templates.md)).

## Choosing ports

`F2`, then unfold **`MIDI IN  [+]`** and click a port's row: `[x]` is a port the app holds open, `[ ]` is one it does not,
and any number may be on at once. A fresh session starts with the first real port the machine reports, skipping ALSA's
virtual `Midi Through` loopback when a real port exists (if the loopback was the only port saved, the next probe chooses a
real one). The session remembers the first port it had open across sessions; if that port is missing next time, the card
says so — `MIDI: none (retrying)` — rather than silently picking a different device.

## What each device hears

Which ports are **open** is the settings card's business ([`13-settings`](13-settings.md)). Which of them a *device* hears
is that device's own card's: `F3`, then `PORTS` — `ALL PORTS`, or a tick per port — and `CHANNEL`, which is `CH ANY` or one
channel of sixteen. A device added with `+` starts with no ports ticked, so tick `ALL PORTS` or its keyboard before
playing it from MIDI. A saved device whose only ticked port was the virtual `Midi Through` loopback is repaired on load
to `ALL PORTS`, so it follows the real keyboard once the loopback is skipped; a device with no ports ticked stays silent.

`ROLE` decides what a message on that channel does. `PLAY + CTRL` plays it and moves the knobs; `CTRL ONLY` answers with the
knobs and ignores notes, which is what a box of faders on a channel of its own wants: moving a knob must not start a note.

So one open port can feed four devices: give each a channel, or let two share one deliberately. Controllers are answered by
the rack's performance map before this filter: `NOTE FOCUS` sends a matching port's notes only to the focused machine and
bypasses its own port/channel filter while still respecting its `ROLE`; when `NOTE FOCUS` is off, notes follow the filters
above exactly.

## Playing notes in

A note from the keyboard plays the voice with its own **velocity**. Two rules decide whether it only plays or also writes:

- **Nothing held:** the note plays over the pattern and changes nothing. This is how you jam against a running line.
- **`STEP` on, or `shift` held:** the note is written into the selected step, with the velocity it arrived with — and a
  hard enough hit marks the step **accented** as well. With `STEP` on, each note you play also walks the selection on, so
  a keyboard player can type a line the way the computer keyboard does.

There is one voice, and the MIDI keyboard and the computer keyboard share it. The last note wins; releasing the computer
keys closes the gate, which also ends a MIDI note that was sounding. **A drum machine takes no notes from a keyboard this
phase** — its card still opens ports and a channel, and a note arriving there changes nothing — because its sixteen voices are
the grid's, not the keyboard's.

## `LEARN`: teaching a control

The rack's performance map is a list of MIDI inputs and what they drive — a focused machine's knobs, strip, sends, mute
and pattern; the focused effect's three knobs, two switches and `ON` (or the three bands and `ON` of an EQ); the master and
tempo; and every selection, transport, pattern and mode action. A new session starts with the eleven factory CCs
([`20-reference`](20-reference.md) lists them). Any control can be re-taught, and a row in the settings card's
`PERFORMANCE` section teaches an action that has no face key:

1. Press **`LEARN`**. Its face changes to **`PICK`** — it is asking which control you mean.
2. Click the face control you want the controller to drive, or click an action row in `PERFORMANCE`. Its face changes to
   **`MOVE`**, and every control that can be taught wears a border while it waits.
3. Move a fader, turn a knob, or press a button/pad on the controller. A dial accepts a CC only; a toggle or action accepts
a CC or a Note. The rack remembers the input and the channel it arrived on, and the map becomes **`CUSTOM`**.

What the controller does *not* do is jump the control the moment it is taught: **dials take pickup**. A fader parked
somewhere else has to reach the knob before it may turn it, so loading a song — or picking up a controller mid-set — can
never slam the patch. The wave switch is the exception: it is a choice rather than a position, so a fader pointed at the
triangle means the triangle. Buttons and actions fire on the press edge; a Note consumed by a button binding never plays a
note or writes a step.

`Escape` gives up on a learn in progress and leaves the mapping as it was. The control that is waiting wears a border, so
you can see which one is about to be bound. A second click on a listening `PERFORMANCE` row also cancels it. Shipped
templates and the exact input tables are in [`29-performance-templates`](29-performance-templates.md).

## The pattern selector

The pattern selector is a separate case, and the one that behaves most like playing: its knob moves the selection
immediately, the **readout shows where you are going**, and the sound follows at the end of the bar. [`11-the-bank`](11-the-bank.md) explains
why it waits. It also takes pickup, so the fader has to be in the zone of the pattern the selection holds before it may move
the selection — otherwise the first message would jump the bank.

## An external clock

If your controller or interface sends MIDI clock (24 pulses per quarter note), the tempo follows it: the readout shows
the tempo the clock implies and the transport runs to it. While clock is arriving, a tempo you set by hand holds until the
next tick replaces it — the clock is the master.

[`15-keyboard`](15-keyboard.md) is the computer keyboard doing most of the same job.
