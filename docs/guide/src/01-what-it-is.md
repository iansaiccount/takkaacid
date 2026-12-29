# What it is

takka-acid is a bass synthesizer built to do one thing: play a single acid line, very well — and, in the same window, a drum
machine to play it over.

One device is **one voice** (the 303) or **sixteen of them** (the drums), and **a bar of steps**: that is the whole machine.
You write a bar of steps, you shape the sound, and the same steps play it — sixteen of them, or twelve, or thirty-two ([`23-pattern-grids`](23-pattern-grids.md)). The 303 is a line of
notes and the drum machine is a grid of strikes, but they are the same bar, the same clock, the same bank and the same
transport — [`22-the-drum-machine`](22-the-drum-machine.md) is the second machine. 64 patterns sit in **eight banks of
eight** — `A1` through `H8` — so a whole night of lines fits in one session.

One window can hold **eight** of those machines. The strip above the panel is the rack: a cell per device, the one you are
editing outlined, each with its own patterns, its own sound, its own name and its own colour. Nothing about writing a line
changes with eleven machine kinds rather than one — you are always editing the device the strip has selected — and
[`18-a-rack-of-devices`](18-a-rack-of-devices.md) is where the rack itself is explained.

## The four things that make the sound

Everything you hear comes from four places:

- **The wave.** A sawtooth is the classic acid sound: bright, buzzy, full of harmonics for the filter to bite.
- **The filter.** A resonant low-pass. Cutoff decides which harmonics survive; resonance decides how hard the filter
  rings at that edge. Most of the character of an acid line lives in these two.
- **The envelope.** It opens the filter on every note and falls away. Decay is how fast it falls; env mod is how far it
  opens. Short decay and a high env mod is the plucked, talking sound.
- **The accent.** A louder, brighter hit on the steps you mark. It is the emphasis the line leans on.

Slide is the fifth gesture but not a fifth knob: a step marked with a slide glides into the next one instead of
retriggering, which is where the 303's liquid phrasing comes from.

## What it is not

The 303 clone is not a sampler, not a workstation, and not a plugin: one line at a time, on purpose. The app also carries the
sampler's polyphonic sibling, **`POLYSAMPLER`**, with a piano roll and chords ([`27-the-poly-sampler`](27-the-poly-sampler.md)), and the **`FM`** six-operator FM synth ([`28-the-fm-machine`](28-the-fm-machine.md)); if you
want a 303, this is the right door.

The drum machine plays samples, but it is not a sampler either: each of its sixteen voices is one sample with an envelope, a
filter and a tuning, in a kit, and nothing on the face slices, maps or layers one. What it adds is rhythm, not sampling —
[`22-the-drum-machine`](22-the-drum-machine.md) says what it is.

What it does have: seven demo songs to start from, sixty-four patterns to fill, MIDI in for a keyboard or a controller,
and a save file that keeps it all.

The next page gets you running.
