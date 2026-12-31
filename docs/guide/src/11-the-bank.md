# The bank

There are **64 patterns** in the machine: **eight banks of eight**. The readout at the right of the top strip
names the one you are on, from `A1` through `H8` — bank letter first, then the pattern's number inside the bank.

A **song** is all sixty-four plus the patch, the tempo, the swing and the switches in settings. So switching patterns and
switching songs are different moves: the first is how you play a set from one patch, the second is how you change
everything at once.

Each demo song arrives with **sixteen one-bar patterns per device in `A1` to `B8`**. The seven original songs keep
their original line and fill as `A1`–`A8` and add `B1`–`B8`; the nine newer songs fill all sixteen. `B9` onward are
empty and waiting.

## Moving between patterns

- **`shift+left`** and **`shift+right`**: previous and next pattern. It happens at once, and the selection goes back to
  step 1, because a new pattern starts at its first step.
- **A learned controller** (CC 21 unless you have taught it somewhere else — [`14-midi`](14-midi.md)). This one is made for playing:
  see below.

The bank moves from the keys and the controller; the old `BANK` and `PATTERN` keys are gone from the face, and
**`BANKS`** in the bottom action row opens the browser of saved songs, banks, racks and demos.

## The swap that waits for the bar

Patterns are a bar long, so a controller that moves the selection as it is turned would restart the bar on every message
and chop the groove to pieces. It does not.

Instead the panel **shows the pattern you are pointing at** while the old one keeps playing, and the swap lands at the end
of the bar, just before the next bar's first note. Turning the knob through four patterns mid-bar does not play four
sixteenths of each; it plays out the bar and starts the one you stopped on.

Stopped, there is no bar to wait for, so the swap happens immediately.

If your controller's knob is not where the pattern is, nothing happens until the knob reaches the pattern you are on — the
pickup rule in [`14-midi`](14-midi.md), there to stop a message from the controller jumping the bank somewhere you did not ask for.

Moving with the keys is immediate: the keyboard is a decision, and the readout follows it at once.

[`12-songs-and-demos`](12-songs-and-demos.md) is what happens when you want to keep all this.

A saved bank also carries each slot's clip envelopes. Loading a bank onto a device remaps those envelopes to the destination device's stable number, so a saved bank's automation follows its patterns to another machine.
