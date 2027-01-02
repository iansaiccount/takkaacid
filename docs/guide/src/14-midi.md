# MIDI

takka-acid listens to one MIDI input, or to several at once. Each plays notes, and the rack has a **performance map**
made of one or more controller layers that can be taught to drive the face, mixer, effects, transport and selection. Seven
shipped controller layouts can fill layers in one click, and several templates can be active together — for example an
APC40 for the mixer and effects and an E-MU Xboard25 for the focused machine ([`29-performance-templates`](29-performance-templates.md)).

## Choosing ports

`F2`, then unfold **`MIDI IN  [+]`** and click a port's row: `[x]` is a port the app holds open, `[ ]` is one it does not,
and any number may be on at once. A fresh session starts with the first real port the machine reports, skipping ALSA's
virtual `Midi Through` loopback when a real port exists (if the loopback was the only port saved, the next probe chooses a
real one). The session remembers the first port it had open across sessions; if that port is missing next time, the card
says so — `MIDI: none (retrying)` — rather than silently picking a different device.

## What each device hears

Which ports are **open** is the settings card's business ([`13-settings`](13-settings.md)). Which of them a *device* hears
is that device's own card's: `F3`, then `PORTS` — `ALL PORTS`, or a tick per port — and `CHANNEL`, which is `CH ANY` or one
channel of sixteen. Every device starts with every open port on every channel — a machine added with `+` included — so it
hears every connected input unless you narrow its `PORTS` or `CHANNEL`. A saved device whose only ticked port was the
virtual `Midi Through` loopback is repaired on load to `ALL PORTS`, so it follows the real keyboard once the loopback is
skipped; a device with no ports ticked stays silent.

`ROLE` decides what a message on that channel does. `PLAY + CTRL` plays it and moves the knobs; `CTRL ONLY` answers with the
knobs and ignores notes, which is what a box of faders on a channel of its own wants: moving a knob must not start a note.

The performance map takes over on the selected machine: a **`FOCUSED`** mapping, a mapping naming the selected device,
and `LEARN` aimed at it all act without needing that machine's `PORTS` or `CHANNEL` ticked. An **`AUTO LOCK`** chain
redirects every `FOCUSED` device-scoped mapping to every device in it instead of the selected one; explicit `DEV n`
mappings, rack and global mappings — tempo, master, transport and the rack effects — stay on their own, and selection
actions still move the selected cell. A mapping that names an **unselected** device explicitly — every face and mixer
control learns one — acts on that machine without selecting it, and only while that machine's `PORTS` and `CHANNEL` both
accept the message. `ROLE` stays about notes: a `CTRL ONLY` machine still hears controller and button mappings.
`NOTE FOCUS` and ordinary note routing keep their own rules: with `NOTE FOCUS` on, notes from a matching port play only the
focused machine; with it off, notes follow the device filters above. A **`KEY LOCK`** chain overrides both `NOTE FOCUS` and
each locked device's `PORTS` and `CHANNEL` filters for notes from every open port, and sends the computer keyboard to
every device in it too; only `ROLE` still gates, so a `CTRL ONLY` machine ignores notes even when locked. Both locks are
chains, clicked with the same shift-click rule as mute and solo
([`18-a-rack-of-devices`](18-a-rack-of-devices.md)); they are live performance state, not saved with the session, and a
rack or song load clears both chains while removing one device drops it from both and leaves the rest. For the computer
keyboard, a `KEY LOCK` chain other than just the selected device auditions on every locked pitched device and writes no
steps or roll notes, while a chain of just the selected device keeps step and roll editing; `Z`/`X` moves every locked
device's octave.

So one open port can feed eight devices: give each a channel, or let two share one deliberately. Each active performance
layer has its own `PORT MATCH` gate on top of the device route; a layer only answers messages from a port matching that
layer's name. To use two controllers with one machine, leave its `PORTS` at `ALL PORTS` (or tick both ports on its card)
and leave its `CHANNEL` at `CH ANY` when they send on different channels.

## Playing notes in

A note from the keyboard plays the voice with its own **velocity**. Two rules decide whether it only plays or also writes:

- **Nothing held:** the note plays over the pattern and changes nothing. This is how you jam against a running line.
- **`STEP` on, or `shift` held:** the note is written into the selected step, with the velocity it arrived with — and a
  hard enough hit marks the step **accented** as well. With `STEP` on, the selection walks on too (on a drum machine the
  walk is on the note's release), so a keyboard player can type a line the way the computer keyboard does. On a drum
  machine a GM drum note writes its voice's hit into the selected step, and with `STEP` off or a card up the note only
  plays live; on the roll faces a held chord waits for the last release and walks once then.

On the monophonic machines (`ACID` and `RE-PLAYER`) there is one voice, and the MIDI keyboard and the computer keyboard share
it: the last note wins, and releasing the computer keys closes the gate, which also ends a MIDI note that was sounding. The
sampler family plays up to ten voices, so a held chord sounds together; the poly faces sound chords from the roll or the
keyboard (the `JUNIOR` six voices, the `TEXZY` eight, the `CEAZY` eight or four, the `CORGY` sixteen in `SINGLE` and eight in
`DOUBLE`). **A drum machine maps incoming notes to its sixteen voices** on their **General MIDI percussion** note numbers: a
note on the device's channel strikes the voice that owns that number, and a note outside the table is ignored. The table is on
[`22-the-drum-machine`](22-the-drum-machine.md#the-midi-note-map).

## `LEARN`: teaching a control

The rack's performance map is a list of MIDI inputs and what they drive — a focused or explicit machine's knobs, strip,
sends, mute, solo, pattern, octave and transpose; the focused or explicit effect/EQ row's knobs, switches and `ON`; the master and
tempo; the drum machine's selected-voice dials, filter picker, `HIT`, voice selector, voice mute, its `SWAP` key and its
`RESET` key (`SWAP RESET` in the mapping browser) (the kit picker is a door, not learnable, like the other heading buttons); the `TR` transpose arrows
(as the `TR` selector in `DEVICE`) teach the transpose targets; the sampler and FM machines'
tone dials, `ZONE`, `ALGO`, both LFOs' six controls each (the `ON`/`OFF` switch is a toggle appended after `RETRIG` at saved-target index 5) and the four amp-envelope dials (`ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`); and every selection, transport and mode action. On a CEAZY, the machine's own dials, its four box keys, the `LINE` selector
and the patch heading and card are not learnable in this round, and on a CORGY its own dials, pickers, four box keys and
patch card are not learnable either: MIDI learn for the Ceazy- and Corgy-specific controls is deferred and not yet
offered, while the shared `ADSR` box keeps its ordinary amp-envelope targets and the shared `RANDOM` box its usual
device-scoped targets. A new session starts with the
eleven factory CCs ([`20-reference`](20-reference.md) lists them). Any control can be re-taught, and a row in the settings
card's `PERFORMANCE` section teaches an action that has no face key. The strip cell's `S` and the mixer's `SOLO` are both
learnable and teach the same `SOLO` target for that strip; the `KEY LOCK` and `AUTO LOCK` keys on a cell and on the mixer
teach the `KEY LOCK` and `AUTO LOCK` targets for that strip. No shipped template maps either lock. Every control in the `RANDOM` box is learnable too, device-scoped and listed under
`PATTERN MAPPINGS`: `REPEAT RANDOM`, the `POLY`/`MONO` mode key (labelled `ROLL MODE` in the mapping browser), the
drum machine's `SWAP` and the `KEY` toggle are toggles, `SWAP RESET` is a trigger and `FORCE NOW` is a trigger that snaps
the bound device's pattern into the song key, `BARS` (1–16) and `SCALE` (the sixteen scales) are
selectors with pickup — a CC sets the position and a Note steps
to the next entry — `DENSITY` is a dial with pickup, and `NOW` is a trigger. A learned `NOW` rolls the bound device's
pattern at once from that device's own `DENSITY`, `SCALE` and mode (or the song key while `KEY` is on): on the selected
device the panel follows the roll, the
step selection clamps, a pending `CLEAR` disarms and a pending step-entry chord cancels, while an explicit `DEV n` binding
rolls that device without moving the focus or the face; either marks the session unsaved, and repeated triggers roll fresh
patterns. The song key picker in the top band is face-only and not learnable. The CHOPPER's bottom-right cell is `AMOUNT`, already learnable as its own target, and its `REPEAT RANDOM` face
teaches the shared target; an older saved chopper binding still applies, labelled `CHOPPER REPEAT` in the mapping browser.
No shipped template maps any `RANDOM` box control, including `KEY` and `FORCE NOW`, and a click in a learn session picks the target instead of changing the
control.

`LEARN` is a sticky session:

1. Press **`LEARN`** (or **`Shift+L`**). Its face changes to **`PICK`** — it is asking which control you mean. Every
   unmapped teachable control wears the pick outline; an already-mapped control wears the mapped-outline colour
   instead, and hovering it adds a `Mapped: <controller> (<input>)` line to its tip for every controller layer that maps
   it.
2. Click any learnable face or mixer control, or click an action row in `PERFORMANCE`. Its face changes to **`MOVE`**, and
   only that control keeps its outline (the mapped colour if it was already mapped) while it waits.
3. Move a fader, turn a knob, or press a button/pad on the controller. A dial accepts a CC only; a toggle or action accepts
   a CC or a Note; a selector — `PATTERN`, `ZONE`, `ALGO`, `BARS`, `SCALE`, drum filter/voice, LFO shape/destination — accepts either, with a
   CC setting it by position and a Note cycling to the next entry. The rack remembers the input and the channel it arrived
   on, and the layer that took it becomes **`CUSTOM`** (the heading shows `CUSTOM` beside any other active templates).

After a binding the session returns to **`PICK`**, so you can click the next control without pressing `LEARN` again. The
session survives changing device or face, and it ends when you press `LEARN`/`Shift+L` again, press `Escape` with no card
up, apply a template, or clear the map.

A learned binding edits the layer matching the port it arrived on; on a single-layer map, learning from a port the old
`PORT MATCH` did not accept clears that port match (and the template name) so the new binding works. The new input replaces
any binding for the same target in that layer in place, clears another binding already using the same input in that layer
(leaving that target unmapped), and removes an overlapping channel-agnostic binding on a channel-specific learn. While
`LEARN` is active, the face and mixer controls it guards cannot be turned or toggled accidentally.

What the controller does *not* do is jump the control the moment it is taught: **dials take pickup**. A fader parked
somewhere else has to reach the knob before it may turn it, so loading a song — or picking up a controller mid-set — can
never slam the patch. The wave switch is the exception: it is a choice rather than a position, so a fader pointed at the
triangle means the triangle. Buttons and actions fire on the press edge; a Note consumed by a button binding never plays a
note or writes a step.

`Escape` gives up on a learn in progress and leaves the mapping as it was. A second click on a listening `PERFORMANCE` row
also cancels it. Shipped templates and the exact input tables are in
[`29-performance-templates`](29-performance-templates.md).

## The mapping browser

The **`MAPPINGS`** row at the top of `PERFORMANCE` opens a full scrolling card listing every binding from every active
controller layer, in layer then map order. Its header shows `MAP: <template(s) or CUSTOM>`, `PORT MATCH: <match(es) or ANY>`,
`NOTE FOCUS ON/OFF` and `bindings n / 256` (the map's total). Opening the card ends an active face learn session.

![The mapping browser](img/mapping-card.png)

The **section dropdown** in the title row works like the FM patch card's bank selector. Click it to choose `ALL MAPPINGS`,
`DEVICE MAPPINGS`, `PATTERN MAPPINGS`, `MIXER MAPPINGS` or `TRANSPORT MAPPINGS`. Choosing a section filters the rows and
resets the scroll to the top; a click outside the menu closes the menu, not the card. Device holds the machine's tone,
drum, amp-envelope, `ZONE`, `ALGO` and LFO controls; Pattern holds `PATTERN`, pattern slots/next/prev, `OCT`, `TRANS`, `REVERSE`, `STEP`,
`SWING` and the `RANDOM` box controls — `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE`, `ROLL MODE`, `KEY`, `FORCE NOW` and the drums' `SWAP` and `SWAP RESET`, plus an old
chopper repeat binding labelled `CHOPPER REPEAT`; Mixer holds faders, pan, sends, pre/post, mute, solo, the two locks, master and effects; Transport holds play/pause/stop/panic,
tempo, focus/selection, `NOTE FOCUS` and the `ROLL`/`MIX` face switches.

Each row has a `SOURCE` controller column, then the input (`CC 74 CH 1`, `NOTE 36 CH 2`, or `ANY` for a channel-less
input) and the target with its scope resolved — `FOCUSED` for a target scoped to the selected machine, or `DEV n <name>`
for an explicit device. A template binding shows its template name in `SOURCE`. Re-mapping keeps the row's source
controller, even when the template name is cleared; learning an input from another controller updates the source to that
controller's port name, and an old or custom binding with no controller shows `CUSTOM / ANY`.

Each row has three keys, and there is no typing on the card: input and target changes always come from the panel or a
controller.

- **`RE-LEARN INPUT`** arms a single-shot listen for that row's target. The card stays open and shows `MOVE A CONTROL`; the
  next eligible controller input replaces that row's input in place under the same port-match and overlap rules. Any other
  target already using that input is unmapped and its binding removed, and the row stays where it was. The `SOURCE` column
  keeps the same controller, or updates to the new controller's port name if the input came from another one. `Escape`
  cancels the listen without closing the card.
- **`CHANGE TARGET`** closes the card and waits for a face or mixer pick while keeping the row's existing input. The
  learnable controls highlight and normal edits are guarded; clicking one moves the input to that target and reopens the
  card on the updated row, keeping its `SOURCE` controller. If the picked control belongs to another section, the dropdown
  follows the moved row to that section so it stays visible. `Escape` cancels and reopens the card unchanged.
- **`DELETE`** removes that one binding. That layer becomes `CUSTOM` (the map heading joins it as `CUSTOM` beside any other
  templates); `PORT MATCH` is kept unless you clear the map or learn from a non-matching port. Help, save and the unsaved
  lamp all follow the edit.

`CLOSE`, `Escape` or a click outside closes the card; clicking its blank face does not. The wheel or trackpad
scrolls the band, and the wider scrollbar can be clicked or dragged; the map holds up to 256 bindings.

## The pattern selector

The pattern selector is a separate case, and the one that behaves most like playing: its knob moves the selection
immediately, the **readout shows where you are going**, and the sound follows at the end of the bar. [`11-the-bank`](11-the-bank.md) explains
why it waits. It also takes pickup, so the fader has to be in the zone of the pattern the selection holds before it may move
the selection — otherwise the first message would jump the bank.

## An external clock

If your controller or interface sends MIDI clock (24 pulses per quarter note), the tempo follows it: the readout shows
the tempo the clock implies and the transport runs to it. While clock is arriving, a tempo you set by hand holds until the
next tick replaces it — the clock is the master. While a `TEMPO` automation lane drives a playing `SONG`, the lane drives
the sound and the readout; the clock follower and a learned `TEMPO` fader still write the manual base, which returns in
`PATTERN` source, on pause and on stop ([`30-song-and-timeline`](30-song-and-timeline.md)).

[`15-keyboard`](15-keyboard.md) is the computer keyboard doing most of the same job.
