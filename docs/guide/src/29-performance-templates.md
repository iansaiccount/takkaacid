# Performance templates

![The PERFORMANCE section open](img/performance-card.png)

The rack has one **performance map**: a list of MIDI inputs and what each one drives. A shipped controller template is a
ready-made map you can apply in one click; **`CUSTOM`** is a map you taught yourself. The settings card's
**`PERFORMANCE`** section shows which map is active, what the keyboard focus is doing, and every action that has no face
key. Its `MAPPINGS` row opens the full mapping browser ([`14-midi`](14-midi.md#the-mapping-browser)), where a binding can be
re-learned, retargeted or deleted without typing a number.

## Applying a template

Open `F2` and unfold **`PERFORMANCE  [+]`**. The section lists the seven shipped templates, marks the active one with
`[x]`, and shows `CUSTOM` when no template is active. Click a template name to apply it.

- **One active map.** Applying a template replaces the rack's map: you cannot run two templates at once. `CLEAR` empties
  the map and returns it to `CUSTOM`.
- **Saved resolved bindings.** Saving a session writes the resolved bindings, not a pointer to the template table. A later
  change to a shipped template therefore cannot silently change an old song. Saving after applying a template keeps its
  name; saving after teaching a control with `LEARN` saves the map as `CUSTOM`.
- **Port matching.** Every template except `GENERIC 8K/8P` names a case-insensitive substring of the open port name
  (`Xboard25`, `nanoKONTROL2`, `MPK mini`, `APC40`, `APC40 mkII`, `Kontrol F1`). A binding only answers messages from a
  matching port; another port keeps the normal per-device input routing for notes and has its controllers ignored.
  `GENERIC 8K/8P` has no port match and answers every open port. A mapping that names an explicit device also obeys that
  machine's `PORTS` and `CHANNEL`; a `FOCUSED` mapping obeys the selected machine's filters, and rack/global targets have no
  machine filter. No template applies automatically when a port opens.
- **`NOTE FOCUS ON/OFF`.** The `NOTE FOCUS` key is the keyboard-focus switch. When it is **on**, notes from the matching
  port play only the **focused machine** — the selected strip — even if that machine's own device card does not tick the
  controller's port or channel. Its `ROLE` still decides whether it plays notes at all. When it is **off**, notes follow
  each device's own `PORTS` and `CHANNEL` filters, exactly as before. Applying a template sets the template's default
  (`E-MU Xboard25`, `Akai MPK mini` and `GENERIC 8K/8P` are on; the mixer surfaces are off), and you can switch it at any
  time in the card.
- **Overriding with `LEARN`.** Press `LEARN` (or `Shift+L`), pick a control on the face, the mixer or a row in the
  `PERFORMANCE` card, then move or press a controller. The session is sticky: after a binding the key returns to `PICK`
  for the next control. The new binding replaces any binding with the same target or the same input, a channel-specific
  learn removes an overlapping channel-agnostic binding as well, and the map becomes `CUSTOM`. A dial accepts a CC only;
  a toggle or action accepts a CC or a Note; a selector (`PATTERN`, `ZONE`, `ALGO`, drum filter/voice, LFO shape and
  destination) takes a CC as an absolute position and a Note as the next entry. Learning from a port the old `PORT MATCH`
  did not accept clears that port match and the template name so the new binding works. New binds keep the channel they
  arrived on, so the APC40's eight faders can share CC 7 on different channels. The mapping browser's `RE-LEARN INPUT`,
  `CHANGE TARGET` and `DELETE` use the same rules; `DELETE` makes the map `CUSTOM` and keeps `PORT MATCH`.
- **Focus and scope.** Template and card controls use the focused layer: device targets act on the selected strip and
  effect targets on the focused band row (`TRACK FX 1`, `TRACK FX 2`, `GLOBAL FX 1`, `GLOBAL FX 2`, `TRACK EQ`,
  `GLOBAL EQ`), which the card shows as `FOCUS: DEVICE <name> / EFFECT <label>`. Face and mixer picks learn explicit
  device and scope targets — `DEV n <name>`, `TRACK FX 1`, `GLOBAL EQ` and so on — that act on that machine without
  selection and are gated by its `PORTS` and `CHANNEL`. The mapping browser shows `FOCUSED` for the first layer and
  `DEV n <name>` for an explicit device. Clicking a mixer band heading or control still focuses that row, and the
  focused row wears a ring.
- **Clearing.** `CLEAR` removes every binding, clears the template name and port match, and turns note focus off. The
  session is marked unsaved when a template is applied or cleared.

## What the targets do

**Focused machine and face.** The seven tone knobs (`WAVEFORM`, `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`,
`ACCENT`), `VOLUME` (the strip fader), `SWING` and `PATTERN` act on the focused machine. Dials take **pickup** — a parked
fader has to reach the control before it moves it — except `WAVEFORM`, which snaps to its nearest face. The pattern
selector snaps into one of the eight pattern zones and waits for the bar like every pattern change.

**Mixer strip.** `PAN`, `SEND 1` / `SEND 2` (the strip's own effect sends), `GLOBAL SEND 1` / `GLOBAL SEND 2` (the rack's
shared slots), `SEND PRE` (toggle between pre-fader and post-fader sends) and `MUTE` (toggle the strip) act on the focused
machine's strip. A track cued by position in a template (`TrackAt`) is resolved to the device number sitting in that rack
slot when the template is applied, and that number is what the saved map keeps.

**Effect or EQ.** `KNOB 1..3`, `SWITCH 1..2` and `ON` act on an explicit `TRACK FX 1/2`, `GLOBAL FX 1/2`, `TRACK EQ` or
`GLOBAL EQ` row when learned from the band, or on the focused row through a template or card target. On an effect slot
they are its three knobs, its two switches and its on/off key. On `TRACK EQ` or `GLOBAL EQ` the three knobs are `LOW`,
`MID` and `HIGH`, `ON` toggles the EQ, and there are no switch targets. `FX SWITCH`/`FX ON` names remain in old saved
maps and resolve through the focused row.

**Rack.** `TEMPO` moves the shared tempo cell. `TEMPO -` and `TEMPO +` nudge it one BPM; `MASTER` moves the rack's master
fader.

**Drum selected voice.** `DRUM ATTACK` … `DRUM TUNE`, `DRUM FILTER`, `DRUM HIT`, `DRUM VOICE` and `DRUM VOICE MUTE` act
on the target drum machine's currently selected voice. The voice selector is a selector over the sixteen voices; the
mute toggles that voice's mute bit; `HIT` auditions it. A channel-routed controller on an unselected drum machine still
reaches that machine's own selected voice.

**Sampler and FM.** `ZONE` and `ALGO` are selectors over the patch's zones and over algorithms 0..=31; `LFO 1`/`LFO 2`
follow both machines' `RATE` and `DEPTH` dials, `RETRIG`, and the `SHAPE`/`DEST` selectors (LFO 2's destination cycles
through its allowed list). The six tone dials are the ordinary `Knob` targets.

**Selection, transport and pattern actions.** `DEVICE 1..4`, `DEVICE PREV/NEXT` and `EFFECT PREV/NEXT` pick the focused
machine or effect band row. `EFFECT TRACK FX 1` … `EFFECT GLOBAL EQ` choose a band row directly. `PATTERN 1..8` selects a
slot in the current bank; `PATTERN PREV/NEXT` step within it. `OCT -/+`, `TRANS -/+`, `REVERSE` and the pattern actions
take a device scope too, so a face or mixer pick addresses that machine without selecting it. `PLAY`, `PAUSE`, `STOP`,
`PANIC`, `STEP`, `ROLL`, `MIX` and `NOTE FOCUS` do what their face keys do. Buttons and actions fire on the press edge:
a NoteOn with velocity above zero, a NoteOff or zero-velocity NoteOn releasing it, or a CC at 64 and above on and below 64
off. A note consumed by a button binding never plays a note or writes a step.

The `PERFORMANCE` card lists every action target with its bound input or `--`. Clicking a row starts the sticky `LEARN`
session for it; a second click cancels the pending pick, and `Escape` closes the card first (a second
`Escape` cancels the pending pick). `MAPPINGS` opens the full browser of every binding,
with `RE-LEARN INPUT`, `CHANGE TARGET` and `DELETE` ([`14-midi`](14-midi.md#the-mapping-browser)).

## `E-MU Xboard25`

- **Port match:** `Xboard25`. **Note focus:** on. **Input setup:** assign the Xboard's sixteen programmable knobs in the
  controller's own Edit → knob → data → Enter sequence to CC 21–36, in the order below. Its keys play the focused machine
  while `NOTE FOCUS` is on.

| Physical control | MIDI input | Target |
|---|---|---|
| `KNOB 1` | CC 21 | Focused `WAVEFORM` |
| `KNOB 2` | CC 22 | Focused `TUNING` |
| `KNOB 3` | CC 23 | Focused `CUT OFF` |
| `KNOB 4` | CC 24 | Focused `RESONANCE` |
| `KNOB 5` | CC 25 | Focused `ENV MOD` |
| `KNOB 6` | CC 26 | Focused `DECAY` |
| `KNOB 7` | CC 27 | Focused `ACCENT` |
| `KNOB 8` | CC 28 | Focused `VOLUME` (track level) |
| `KNOB 9` | CC 29 | Focused `PAN` |
| `KNOB 10` | CC 30 | Focused `SEND 1` |
| `KNOB 11` | CC 31 | Focused `SEND 2` |
| `KNOB 12` | CC 32 | `FX KNOB 1` |
| `KNOB 13` | CC 33 | `FX KNOB 2` |
| `KNOB 14` | CC 34 | `FX KNOB 3` |
| `KNOB 15` | CC 35 | Focused `SWING` |
| `KNOB 16` | CC 36 | `TEMPO` |

**Unmapped and limits:** the keyboard plays notes (focused when `NOTE FOCUS` is on); pitch/mod wheels, pedals and
aftertouch are not mapped. The sixteen knobs act on the focused device/effect, so selecting another machine or band row
re-points them.

## `Korg nanoKONTROL2`

- **Port match:** `nanoKONTROL2`. **Note focus:** off — a fader and knob surface with no keyboard. **Input setup:** none;
  these are the factory CC-mode defaults on global MIDI channel 1, pinned here.

| Physical control | MIDI input | Target |
|---|---|---|
| `FADER 1`–`FADER 4` | CC 0–3 | Rack strip volumes, slots 1–4 (`TrackAt`) |
| `FADER 5` | CC 4 | `MASTER` |
| `FADER 6` | CC 5 | Focused `PAN` |
| `FADER 7` | CC 6 | Focused `SEND 1` |
| `FADER 8` | CC 7 | Focused `SEND 2` |
| `KNOB 1`–`KNOB 3` | CC 16–18 | `FX KNOB 1`–`FX KNOB 3` |
| `KNOB 4`–`KNOB 7` | CC 19–22 | Focused `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` |
| `KNOB 8` | CC 23 | Focused `VOLUME` |
| `SOLO 1`–`SOLO 4` | CC 32–35 | `DEVICE 1`–`DEVICE 4` |
| `MUTE 1`–`MUTE 4` | CC 48–51 | Rack strip mutes, slots 1–4 (`TrackAt`) |
| `MUTE 5` | CC 52 | Focused `MUTE` |
| `REC 1` | CC 64 | `STEP` |
| `PLAY` | CC 41 | `PLAY` |
| `STOP` | CC 42 | `STOP` |
| `CYCLE` | CC 46 | `PAUSE` |
| `FF` | CC 44 | `PANIC` |
| `PREV TRACK` / `NEXT TRACK` | CC 58 / 59 | `DEVICE PREV` / `DEVICE NEXT` |
| `PREV MARKER` / `NEXT MARKER` | CC 61 / 62 | `PATTERN PREV` / `PATTERN NEXT` |

**Unmapped:** `SOLO 5`–`SOLO 8` (CC 36–39), `MUTE 6`–`MUTE 8` (CC 53–55), `REC 2`–`REC 8` (CC 65–71), `REW` (CC 43),
transport `REC` (CC 45), `SET MARKER` (CC 60), and LED feedback. Change the control mode in KORG KONTROL Editor if the unit
is in a DAW mode rather than CC mode.

## `Akai MPK mini`

- **Port match:** `MPK mini`. **Note focus:** on. **Input setup:** none; factory CC 70–77 for the knobs and notes 36–43
  for the pads. Its keys play the focused machine when `NOTE FOCUS` is on.

| Physical control | MIDI input | Target |
|---|---|---|
| `KNOB 1`–`KNOB 3` | CC 70–72 | `FX KNOB 1`–`FX KNOB 3` |
| `KNOB 4`–`KNOB 7` | CC 73–76 | Focused `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY` |
| `KNOB 8` | CC 77 | Focused `VOLUME` |
| `PAD 1`–`PAD 4` | Notes 36–39 | `DEVICE 1`–`DEVICE 4` |
| `PAD 5` | Note 40 | `EFFECT PREV` |
| `PAD 6` | Note 41 | `EFFECT NEXT` |
| `PAD 7` | Note 42 | `FX ON` |
| `PAD 8` | Note 43 | `PANIC` |

**Unmapped:** the keys play the focused machine; joystick, arpeggiator and note-repeat controls are not mapped. A pad
consumed by a binding never plays a note or writes a step; unmapped pad notes follow ordinary note routing.

## `Akai APC40 Mk1`

- **Port match:** `APC40`. **Note focus:** off. **Input setup:** none; this is the factory map from the
  *Communications Protocol for Akai APC40 Controller, Rev 1 (May 1, 2009)*.
  The Mk1 clip grid is **channel-per-column and note-per-row**: the column is the channel (wire channels 0–7, shown as MIDI
  channels 1–8 below), and a row is one note number repeated on those channels. The channel-aware input is what lets one
  template address the whole grid.

| Physical control | MIDI input | Target |
|---|---|---|
| `FADER 1`–`FADER 4` | CC 7, channels 1–4 | Rack strip volumes, slots 1–4 (`TrackAt`) |
| `FADER 5`–`FADER 8` | CC 7, channels 5–8 | Focused `SEND 1`, `SEND 2`, `GLOBAL SEND 1`, `GLOBAL SEND 2` |
| `MASTER FADER` | CC 14 | `MASTER` |
| `KNOB 1`–`KNOB 3` | CC 16–18 | `FX KNOB 1`–`FX KNOB 3` |
| `KNOB 4`–`KNOB 8` | CC 19–23 | Focused `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` |
| Track-select `1`–`4` | Note 0x33, channels 1–4 | `DEVICE 1`–`DEVICE 4` |
| Clip-stop `1`–`4` | Note 0x34, channels 1–4 | Rack strip mutes, slots 1–4 (`TrackAt`) |
| Grid row 1, columns 1–4 | Note 0x35, channels 1–4 | `DEVICE 1`–`DEVICE 4` |
| Grid row 2, columns 1–4 | Note 0x36, channels 1–4 | Rack strip mutes, slots 1–4 (`TrackAt`) |
| Grid row 3, columns 1–8 | Note 0x37, channels 1–8 | `PATTERN 1`–`PATTERN 8` |
| Grid row 4, columns 1–4 | Note 0x38, channels 1–4 | `EFFECT PREV`, `EFFECT NEXT`, `FX ON`, `PANIC` |
| Grid row 5, columns 1–4 | Note 0x39, channels 1–4 | `EFFECT TRACK FX 1`, `EFFECT TRACK FX 2`, `EFFECT GLOBAL FX 1`, `EFFECT GLOBAL FX 2` |
| Scene launch 1–5 | Notes 0x52–0x56 | `PAUSE`, `PANIC`, `PATTERN PREV`, `PATTERN NEXT`, `FX ON` |
| `PLAY` / `STOP` / `RECORD` | Notes 0x5B / 0x5C / 0x5D | `PLAY` / `STOP` / `STEP` |
| `SHIFT` | Note 0x62 | `NOTE FOCUS` |

**Documented Mk1 caveats:** the track-select buttons may not transmit in generic Mode 0 on some firmware; the grid's
note-0x35 row provides the same `DEVICE 1`–`DEVICE 4` focus. **Unmapped:** the crossfader (CC 15), the `PAN` / `SEND A–C`
buttons, record-arm, solo, activator, clip-track, device-bank, navigation, tap-tempo, footswitch controls, and LED output.
No unmapped note falls back to playing a note through this template.

## `Akai APC40 Mk2`

- **Port match:** `APC40 mkII`. **Note focus:** off. **Input setup:** none; this is the factory map from the
  *APC40 MkII Communications Protocol (v1.2)*.
  Unlike the Mk1, the Mk2 clip grid uses **sequential note numbers**: each row has its own block of eight notes, and the
  note number itself names the column.

| Physical control | MIDI input | Target |
|---|---|---|
| `FADER 1`–`FADER 4` | CC 7, channels 1–4 | Rack strip volumes, slots 1–4 (`TrackAt`) |
| `FADER 5`–`FADER 8` | CC 7, channels 5–8 | Focused `SEND 1`, `SEND 2`, `GLOBAL SEND 1`, `GLOBAL SEND 2` |
| `MASTER FADER` | CC 14 | `MASTER` |
| `KNOB 1`–`KNOB 3` | CC 16–18 | `FX KNOB 1`–`FX KNOB 3` |
| `KNOB 4`–`KNOB 8` | CC 19–23 | Focused `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` |
| Grid row 1, columns 1–4 | Notes 0x00–0x03 | `DEVICE 1`–`DEVICE 4` |
| Grid row 2, columns 1–4 | Notes 0x08–0x0B | Rack strip mutes, slots 1–4 (`TrackAt`) |
| Grid row 3, columns 1–8 | Notes 0x10–0x17 | `PATTERN 1`–`PATTERN 8` |
| Grid row 4, columns 1–4 | Notes 0x18–0x1B | `EFFECT PREV`, `EFFECT NEXT`, `FX ON`, `PANIC` |
| Grid row 5, columns 1–4 | Notes 0x20–0x23 | `EFFECT TRACK FX 1`, `EFFECT TRACK FX 2`, `EFFECT GLOBAL FX 1`, `EFFECT GLOBAL FX 2` |
| Track-select `1`–`4` | Note 0x33, channels 1–4 | `DEVICE 1`–`DEVICE 4` |
| Clip-stop `1`–`4` | Note 0x34, channels 1–4 | Rack strip mutes, slots 1–4 (`TrackAt`) |
| Scene launch 1–5 | Notes 0x52–0x56 | `PAUSE`, `PANIC`, `PATTERN PREV`, `PATTERN NEXT`, `FX ON` |
| `PLAY` / `STOP` / `RECORD` | Notes 0x5B / 0x5C / 0x5D | `PLAY` / `STOP` / `STEP` |
| `SHIFT` | Note 0x62 | `NOTE FOCUS` |

**Unmapped:** the remaining grid pads (including unused notes in the 0x00–0x27 block), columns 5–8 of the row mutes and
focus rows, `STOP ALL CLIPS`, the Master button, detail view, and LED output. No hidden fallback plays any unmapped grid
note as a note. The faders and knobs act on focused targets, so selecting another machine or effect band row re-points
them.

## `Traktor Kontrol F1`

- **Port match:** `Kontrol F1` (which also matches ports named `Traktor Kontrol F1`). **Note focus:** off. It is a mixer
  sidecar beside the Xboard: four faders, four filter knobs and sixteen pads, limited to mixing and selection because the
  Xboard covers playing and effect knobs. **Input setup:** put the F1 in MIDI mode (`SHIFT` + `BROWSE`) and program it once
  in Native Instruments **Controller Editor** with this table: faders CC 21–24, knobs CC 25–28, mute/STOP notes 60–63, and
  pads notes 36–51, all on MIDI channel 1.

| Physical control | MIDI input | Target |
|---|---|---|
| `FADER 1`–`FADER 4` | CC 21–24 | Rack strip volumes, slots 1–4 (`TrackAt`) |
| `FILTER KNOB 1`–`FILTER KNOB 4` | CC 25–28 | Rack strip pans, slots 1–4 (`TrackAt`) |
| `MUTE 1`–`MUTE 4` (Mute/STOP) | Notes 60–63 | Rack strip mutes, slots 1–4 (`TrackAt`) |
| `PAD ROW 1`, columns 1–4 | Notes 36–39 | `DEVICE 1`–`DEVICE 4` |
| `PAD ROW 2`, columns 1–4 | Notes 40–43 | `EFFECT TRACK FX 1`, `EFFECT TRACK FX 2`, `EFFECT GLOBAL FX 1`, `EFFECT GLOBAL FX 2` |
| `PAD ROW 3`, columns 1–4 | Notes 44–47 | `EFFECT PREV`, `EFFECT NEXT`, `FX ON`, `STEP` |
| `PAD ROW 4`, columns 1–4 | Notes 48–51 | `PLAY`, `PAUSE`, `STOP`, `PANIC` |

**Unmapped:** the dual-function encoder, `SHIFT`, `SYNC`, `QUANT`, `CAPTURE`, `REVERSE`, `TYPE`, `SIZE`, `BROWSE`
buttons, and LED feedback. These are left to the F1 / Controller Editor; the template is deliberately limited to mixing
and selection, and no unmapped pad plays a note.

## `GENERIC 8K/8P`

- **Port match:** none (answers every open port). **Note focus:** on. The fallback template for an unlisted controller with
  the common eight-knob/eight-pad layout.

| Physical control | MIDI input | Target |
|---|---|---|
| `KNOB 1`–`KNOB 7` | CC 21–27 | Focused `WAVEFORM`, `TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT` |
| `KNOB 8` | CC 28 | Focused `VOLUME` |
| `PAD 1`–`PAD 4` | Notes 36–39 | `DEVICE 1`–`DEVICE 4` |
| `PAD 5` | Note 40 | `EFFECT PREV` |
| `PAD 6` | Note 41 | `EFFECT NEXT` |
| `PAD 7` | Note 42 | `FX ON` |
| `PAD 8` | Note 43 | `PANIC` |

**Unmapped and limits:** any control other than these eight CCs and eight pads is unmapped; keys and unmapped pad notes
follow ordinary note routing, with `NOTE FOCUS` sending matching-port notes to the focused machine. Use `LEARN` to teach
this template's map to your controller's own controls and it becomes `CUSTOM`.

[`14-midi`](14-midi.md) covers ports, per-device routing, learn and pickup. [`13-settings`](13-settings.md) describes the
card this section lives in; [`20-reference`](20-reference.md) lists the words and the factory map.
