# The song timeline

The `SONG` key in the switches row opens the song timeline: a rack-level face that arranges the rack's one-bar patterns over bars. It is not tied to the selected device — every machine in the rack has its own lane.

The face has a **source** key showing `PATTERN` or `SONG`, a **LOOP** key, a `BAR` readout, a **bar ruler**, one **lane** per device, and a bottom band with `PLACE` and `DELETE`.

## Placing clips

A clip is a one-bar pattern from the device's bank, placed on its lane at a bar. Choosing a lane and a bar and pressing `PLACE` places the device's current bank pattern there as a linked clip. A linked clip follows the bank slot: edit the pattern and every clip that links it changes. The clip block reads its slot (`A1`, `B3`) and repeats (`x2`) when it is longer than a bar.

Drag a clip to move it. Drag its right edge to repeat or shorten it; a placement never overlaps its neighbour on the lane. `DELETE` removes the selected clip from the lane; the bank pattern itself stays where it is. The wheel scrolls the visible bar window.

## Playing the song

The **source** key chooses what `PLAY` runs: `PATTERN` plays each device's selected bank pattern as before, and `SONG` plays the arrangement lane by lane. The source change stops the transport. In song source the transport starts at the song playhead, `PAUSE` keeps it, and `STOP` returns it to the start bar.

Click the **ruler** to move the playhead to that bar. The **loop markers** on the ruler set the loop region: drag either marker to a bar, or turn `LOOP` on and off. With `LOOP` on and `SONG` selected, playback wraps from the loop's end back to its start; without it, the song plays to the last clip and stops.

A bar with no clip on a lane is silent for that device. The playhead line crosses the ruler and lanes at the song's tick position, and the `BAR` readout shows the bar it is on.
