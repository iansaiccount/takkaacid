# The timeline view

The `TIMELINE` key in the bottom action row opens the **timeline view**: a rack-level face that arranges the rack's one-bar patterns over bars. It is not tied to the selected device — every machine in the rack has its own lane. Each lane's left-hand device name and its note-arm and automation-arm keys wear that device's own theme colour, matching its cell in the top strip.

![The timeline view: six devices in their own themes](img/song.png)

The view fills the middle of the panel: a **source** key showing `PATTERN` or `SONG`, a **LOOP** key, a `BAR` readout showing the current bar out of the song's total and the elapsed song time out of the total (e.g. `BAR 12/64` and `0:42 / 3:10`), an `EDIT` key, a `FOLLOW` key, the record controls `CLIP`, `SONG`, the `OVERDUB`/`REPLACE` mode key and `UNDO REC`, a **bar ruler** over one **lane** per device, always **all eight lane slots** at a **fixed height**, so the eighth track is never covered. Beneath the device lanes the **`RACK` row is its own lane**, with its own `AUTO` arm for rack targets (master, rack EQ and effects), and each device lane's two drawn arm icons — a musical note for notes and an automation envelope for automation — are both teachable in `LEARN` as `ARM NOTE` and `ARM AUTO`.

Under the lanes sits the taller clip selection band with `UNDO`, `SPLIT`, `DUP`, `MAKE UNIQUE`, `CAPTURE`, `PLACE` and `DELETE`. Automation and clip envelopes open in a strip under the lanes — they **never hide the track list** — and the `LANE` / `ENV` picker is a **picker card** over the lanes, dismissed by choosing a target, or by pressing `LANE` again.

While the timeline view is open the bottom action row's view key reads `DEVICE` and returns to the device view; from the device or mix view it reads `TIMELINE`; `Shift+Q` toggles between the timeline view and the device view. Holding `Ctrl` underlines the shortcut letter on every timeline control — `Ctrl+P` source, `Ctrl+L` loop, `Ctrl+I` clip target, `Ctrl+O` song target, `Ctrl+R` record mode, `Ctrl+U` undo rec, `Ctrl+E` edit, `Ctrl+F` follow, `Ctrl+N` snap, `Ctrl+H` touch/latch, `Ctrl+A` lane, `Ctrl+J` env, `Ctrl+Z` undo, `Ctrl+T` split, `Ctrl+D` dup, `Ctrl+M` make unique, `Ctrl+K` capture, `Ctrl+G` place and `Ctrl+B` delete — listed in [`15-keyboard`](15-keyboard.md).

## Placing clips

A clip is a one-bar pattern from the device's bank, placed on its lane at a bar. Choosing a lane and a bar — clicking a lane's empty row selects that device and bar — and pressing `PLACE` places the device's current bank pattern there as a linked clip. A linked clip follows the bank slot: edit the pattern and every clip that links it changes. The clip block reads its slot (`A1`, `B3`) and repeats (`x2`) when it is longer than a bar.

Drag a clip to move it. Drag its right edge to repeat or shorten it; a placement never overlaps its neighbour on the lane. `DELETE` removes the selected clip from the lane; the bank pattern itself stays where it is. The vertical wheel and a horizontal wheel or trackpad both scroll the visible bar window; small trackpad steps accumulate.

## Playing from the timeline

The **source** key chooses what `PLAY` runs: `PATTERN` plays each device's selected bank pattern as before, and `SONG` plays the arrangement lane by lane. The source change stops the transport. In `SONG` source the transport starts at the song playhead, `PAUSE` keeps it, and `STOP` stops in place — `PLAY` carries on from the playhead it kept. A second `STOP` while already stopped rewinds the song playhead to the loop start when `LOOP` is on, or to the song start when it is off; if that lands on the loop start, a third `STOP` returns to the timeline start.

Click the **ruler** to move the playhead to that bar. The loop region is set by dragging the two visible loop handles on the ruler — one for its start and one for its end — and turning `LOOP` on makes that region loop while `SONG` plays; without it, the song plays to the last clip and stops.

A bar with no clip on a lane is silent for that device. The playhead line crosses the ruler, the lanes and the automation strip at the song's tick position, with the clip-envelope strip marking the local bar tick when its bar is playing, and the `BAR` readout shows the bar it is on. `FOLLOW` (`Ctrl+F`) pages the bar window to keep the playing bar in view. The deck's `BACK` / `FWD` keys, and `,` / `.`, step the song playhead one bar back or forward without interrupting Pattern playback; backward stops at bar zero.

## Recording a clip

`CLIP` is the clip record target: it writes the performance into each armed track's selected bank pattern, folded to one bar. A track is armed from its lane's note-arm icon (the musical note) or automation-arm icon (the envelope). `RECORD` on the deck (or `R` / `F9`) arms recording — starting the transport if it is stopped — and the pass begins at the next bar line. Pressing `RECORD` again cancels an arm or ends the pass; `STOP` also ends it. A pass that records nothing changes nothing.

`OVERDUB` keeps existing notes and merges new ones; `REPLACE` clears the target pattern on the pass's first event. Each pass across a bar line is its own take. `UNDO REC` drops the last recorded pass — or cancels the pass in flight — and repeated presses walk back through earlier passes. Any manual edit clears the record undo stack, so `UNDO REC` never restores over later edits. The note-arm and automation-arm icons live on each lane; the note icon is the note record arm and the envelope is the automation arm. `Shift+F9` and `Ctrl+Shift+F9` toggle the selected device's note and automation arms from the keyboard.

## Recording into the arrangement

`RECORD` always records. `SONG` is lit by default and is an indicator of what `RECORD` will capture, never a gate: if neither target is lit, pressing `RECORD` lights `SONG` and captures to the arrangement. `CLIP` lit is the one opt-in exception — with `SONG` unlit it records into the selected bank pattern instead. Both may be lit at once; a single pass then writes both the bank pattern and the arrangement and is undone by one `UNDO REC` press; `CLIP` works in either source.

In `PATTERN` source a song pass takes over seamlessly at the next bar line: the pattern keeps playing while the pass is armed, and at the bar line the source flips to `SONG` at the current song playhead bar without stopping the transport. In `SONG` source the pass begins at the current playhead bar as before. While a pass is armed or recording, the arrangement fill puts each unmuted device's live pattern in the gaps, so the timeline clip plays where one exists and the pattern fills the gaps where the timeline is empty; no bar goes dry at the boundary.

A pass leaves existing timeline material exactly as it was; only what you change lands on it. Notes written over a bar make that bar an owned clip, and a bar that already holds a linked or repeated clip is made unique for the bars that receive notes while untouched bars stay linked; notes held across a bar line stop at the end of the bar they started in. A pattern switch during a pass becomes a linked launch at the next bar line and extends through the bars that follow while the switch stays active, overwriting from that bar onward. Muting a track writes nothing and leaves its gaps silent; unmuting it writes its current pattern again at the next bar line. A song-target pass needs no track arm: each unmuted device's selected pattern fills the gaps as the pass records.

A pause holds the pass: pausing the transport does not end the take, and resuming at the next bar line continues the same take. Pressing `RECORD` again ends the pass without stopping the transport; `STOP` also ends the pass and stops the transport; `UNDO REC` drops the pass's real writes as one take and repeated presses walk back through earlier passes. A song-target pass keeps the transport rolling through empty bars past the current end of the arrangement, so it can extend a new song while it records.

Each loop traversal is a new pass and its own take: `UNDO REC` walks back through the takes to the arrangement before the first pass. `OVERDUB` keeps notes already in a bar and merges new ones; `REPLACE` replaces notes in a bar when it is touched, without resetting the arrangement, so earlier takes survive a loop traversal.

## Editing a clip

Select a clip and click `EDIT` (or double-click the block) to open that bar in the machine's own editor: the step row for `ACID` and `SAMPLER`, the grid for `DRUMS`, the roll for `POLYSAMPLER` and `FM`. A slim `BAR nn` strip with `BACK` sits over the editor. `BACK` or Escape returns to the timeline view with the selection and scroll kept; `left` / `right` move to the neighbouring bar when a placement covers it. Editing an owned clip changes only that clip, while editing a linked clip edits its bank slot and every bar linking it follows.

`SPLIT` splits the selected clip at the selected bar, `DUP` copies the selected placement at its immediate end, refusing when that bar is occupied, `MAKE UNIQUE` gives a linked or repeated bar its own owned copy, and `CAPTURE` writes the selected bar's pattern into the device's selected bank slot, saying which bar and slot in the notice. `DELETE` removes the selected clip (the `Delete` key does the same while the timeline view is open). `UNDO` (or `Ctrl+Z` on the timeline or in the bar editor) undoes the last timeline edit; this is a separate stack from `UNDO REC`, and a manual edit clears the record undo stack.

## Automation

`SNAP` snaps automation point edits and recorded points to 1/16 ticks; off allows any tick. `TOUCH` / `LATCH` is the automation record mode: `TOUCH` rejoins the lane after release, while `LATCH` holds the last value. The `RACK` row below the lanes is its own lane with its own `AUTO` arm for rack targets (master, rack EQ and effects); each device lane's automation-arm icon records that track's controls.

`LANE` opens the picker card over the lanes for the selected track or `RACK` row, listing valid targets that do not already have a lane; choosing a target adds its lane and closes the card. When the selected track or `RACK` lane has any automation, an inline automation strip opens under the lanes, above the `RACK` lane — the track list stays visible, as the lane list sits on the left of the strip and windows around the selected lane. A lane row has `ON` / `OFF` and `X` to toggle or delete it; clicking the strip adds a point, dragging a point moves it, `DEL PT` or `DELETE` removes the selected point, and `CURVE` cycles `HOLD`, `LINEAR` and `SMOOTH`. Switch lanes such as `MUTE` and `EQ ON` draw and edit as steps between 0 and 1.

Automation plays over the manual base without writing the knobs or faders, so stopping, saving and loading keep the manual values. While the song plays, the face's tone dials, `VOLUME` and `SHUFFLE` show the value the song is driving, the tone dials marked by an accent ring; a dial the song is driving refuses the hand, and the manual base is kept untouched and returns when the transport stops. Recording needs the `SONG` target and the matching automation-arm icon (or `Ctrl+Shift+F9`); `UNDO REC` restores recorded lanes and `UNDO` (or `Ctrl+Z`) restores lane edits.

## Clip envelopes

`ENV` opens the selected bar's `CLIP ENVELOPE` view in the strip under the lanes when that bar has a clip; a bar with no clip opens no strip, so the lanes keep their full height and the track list stays visible. A clip envelope is one bar long and loops with its clip, in both `PATTERN` and `SONG` playback: a linked clip edits its bank slot's envelope map, while an owned clip carries its own envelopes. `LANE` opens the picker card over the lanes for that device's own controls (no rack targets and no duplicates); `SNAP` snaps point edits to the pattern's cell grid, and clicking the strip adds a point, dragging moves it, `DEL PT` or `DELETE` removes the selected point, `CURVE` cycles `HOLD`, `LINEAR` and `SMOOTH`, and each lane row's `X` deletes the lane. Switch targets stay on 0 and 1.

Playback resolves a song lane first, then the playing clip's envelope, then the manual control value; when a clip has no envelope for a target the manual value returns with no restore step. Recording into `CLIP` with an automation arm writes control moves into the selected bank slot's envelope, folded to one bar; with `SONG` also armed the same move writes both the song lane and the clip envelope under one `UNDO REC` entry.
