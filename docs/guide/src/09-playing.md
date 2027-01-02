# Playing it

![The transport](img/transport.png)

**`PLAY`** starts the line, **`PAUSE`** stops the clock and keeps the bar, and **`STOP`** stops in place — a second `STOP`
while already stopped rewinds the song playhead to the loop start when `LOOP` is on, or to the song start when it is off;
a third `STOP` returns from the loop start to the timeline start. The space bar
plays and pauses. The deck says what is happening rather than what happened last: `PLAY` is lit while the line runs, `PAUSE`
while it is paused. **`PANIC`** is the danger key beside them: it stops every machine immediately, cuts all sound including
held notes and effect tails, and leaves the transport stopped so the next `PLAY` starts a clean bar.

![The panel while the transport runs](img/running.png)

## Tempo

The tempo readout sits in the top strip, in BPM, from **40–300**. Two things move it a BPM at a time:

- the two small stacked arrow keys beside the tempo's number, one BPM each way.
- `shift+up` and `shift+down` on the computer keyboard.

There is a third way in, and it is not a nudge: a learned controller fader throws the tempo wherever you leave it
([`14-midi`](14-midi.md)).

While a `TEMPO` automation lane drives a playing song, the tempo readout shows the lane's BPM with a rectangular accent
outline, and the nudge controls (`TEMPO -` / `TEMPO +`, `shift+up` / `shift+down` and the controller's tempo nudges) refuse
outside a capturing recording pass: no manual write and no unsaved flag. During a capturing `RACK` `AUTO` + `SONG` recording pass they
write the manual BPM and record the moves into the `TEMPO` lane, and the readout stays on the driven BPM rather than latching
onto the manual base. The manual tempo, a learned controller fader and an external MIDI clock follower all remain the manual
base ([`30-song-and-timeline`](30-song-and-timeline.md)).

Holding `shift+up` or `shift+down` sweeps the tempo; the up and down arrows are the only keys in the panel that repeat while
held.


## Swing

Swing makes the first of each pair of steps long and the second short by the same amount, so a pair always lasts exactly
two steps and the bar length never changes however far you turn it. At zero the steps are even; turned up, the second
of each pair arrives late and the line leans. That lean is the shuffle.

The knob is **`SHUFFLE`**, in the `PATTERN` box of the performance row, and it is
[`10-performance-row`](10-performance-row.md)'s subject.

## Why the step LED follows the sound

The panel keeps no clock of its own. Every frame it asks the **audio engine** where it is in the pattern and lights the LED
over that step, so the light is where the sound is rather than where a timer in the panel thinks it should be.

Two things follow. The light and the sound cannot drift apart when the machine is busy: the panel may skip a frame, and the
light is then a frame behind, but it never runs ahead of what you hear. And because a step that holds a note keeps its LED
lit whether or not the transport is on it, the *moving* light is easiest to follow across the rests — which is exactly
where you want to know where the bar is.

It asks for the engine's **direction** as well as its position, because a line can run backwards. `REVERSE` (in the `PATTERN` box)
reads the pattern from its other end while the clock keeps counting up, so the light is on the step that sounds, not the step the clock is on: on a
reversed line it walks back along the keys, right to left, while the notes stay where you wrote them. `REVERSE` pressed under a
running line waits for the bar, and the light waits with it — the bar that is playing finishes the way it began, and the light
turns over at the bar line with the sound, never a bar early.

A stopped line lights no position: the row shows which steps carry notes and nothing else.

## Starting and stopping

`PAUSE` leaves the step where it is and `PLAY` carries on from it; a `PAUSE` with nothing to pause — from a stopped
line — says `NOTHING TO PAUSE` in the strip rather than doing nothing at all. `STOP` stops in place too: in `PATTERN` source
the next play still starts the bar from step 1, with the clock on the downbeat, while in `SONG` source `PLAY` carries on from
the song playhead it kept. A second `STOP` while already stopped rewinds the song playhead to the loop start when `LOOP` is
on, or to the song start when it is off, and a third `STOP` returns from the loop start to the timeline start; pattern source has no song playhead to rewind. Nothing is quantised: your
presses land when you press them.

The pattern itself is untouched by any of this. The transport is performance, not part of the file: playing, pausing and
stopping mark nothing unsaved, because the session that gets saved has no field for them.

[`10-performance-row`](10-performance-row.md) is what to reach for while the line is playing.
