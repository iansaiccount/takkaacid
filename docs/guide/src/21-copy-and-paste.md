# Copying and pasting a pattern

`Ctrl+C` copies the pattern on the panel. `Ctrl+V` pastes it into the pattern on the panel.

![The status line saying "pasted A1 into A2"](img/clipboard-notice.png)

The **`COPY`** and **`PASTE`** keys sit in the `PATTERN` box's heading column on the non-drum faces and the drum face
alike; `COPY` writes what `Ctrl+C` writes and wears an inner collar while the clipboard holds the pattern on screen.
**`PASTE`** uses the same paste path: it is lit and clickable only while the clipboard holds a
pattern this build can paste, and greyed out and unclickable when the clipboard is empty or holds something else.

## What a copy takes

The whole bar as it is on screen — its steps, its notes, step lengths, grid and all — and the name of the slot they came from,
so the session says `copied A1` and nothing else changes. A pattern with notes carries them on the clipboard, and a pattern
without notes writes no note list at all.

## What a paste does

It replaces the pattern in the slot on the panel, in the device on the panel, and says what it replaced: `pasted A1 into A2`.
Pasting a pattern with no notes onto a `POLYSAMPLER` converts its sounding steps into notes at their columns, carrying
pitch, velocity, accent and length clipped to the bar, and dropping slides, so a line copied from a 303 plays in the roll;
a pattern that already has notes is pasted verbatim, and a mono machine keeps the step pattern as it was
([`27-the-poly-sampler`](27-the-poly-sampler.md)).

There is **no undo** outside the roll, and that is on purpose: the pattern a paste replaces is the one you can see, and the
notice names both halves so you know what just went. A paste made while a `POLYSAMPLER`'s roll is open joins that roll
session's undo history, so `Ctrl+Z` brings back the pattern it replaced until the roll closes
([`27-the-poly-sampler`](27-the-poly-sampler.md)). A paste also makes an armed `CLEAR` stale, so the next click on `CLEAR`
asks again rather than emptying a pattern you have just filled.

The engine picks the new pattern up at its next block, so a paste lands while the line is running — no stop, no restart of the
bar.

## Where the pattern can go

Anywhere the panel can be:

- another slot in the same device — copy `A1`, `shift+right` to `A2`, paste;
- another device — `Ctrl+2` to put that device on the panel, then paste;
- **another window** — the clipboard is text on the operating system's, so a pattern copied in one session of the app can be
  pasted into another, and the two need not be on the same machine.

## What is on the clipboard

Text. A magic first line, then the pattern as JSON, which means a paste knows whether it is looking at one of ours: text from
anywhere else — a letter, a URL, an image — says `the clipboard has no pattern` rather than doing something surprising.

It also means the clipboard is the system's, not the session's: copying a pattern replaces whatever was on it, and nothing
about the clipboard is written to the session file.

## While a card is open

A card's name field keeps the clipboard for itself: with the cursor in it, `Ctrl+C` and `Ctrl+V` are the field's. Everywhere
else on the face, they are the pattern's.
