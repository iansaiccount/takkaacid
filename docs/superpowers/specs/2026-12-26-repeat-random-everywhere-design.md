# Extend REPEAT RANDOM to every device — design (phase 54)

## Intent and why

The CHOPPER's `REPEAT RANDOM` — a live per-bar re-roll — is the best-liked part of the round, and every machine but the
drum grid has face room for it. This phase extends it to the other seven kinds, reusing the existing randomiser rather
than building a parallel one. Two related changes ride along: unticking `REPEAT RANDOM` must commit the evolved pattern
like any other edit (so it saves), and the acid machine's knob row moves up to the screen position the other machines
already use for their top row.

## Goals

- `REPEAT RANDOM` on every kind except `DRUMS` (the drum grid has no room this round and its hits are not scale-based).
- For the non-chopper kinds the per-bar re-roll **reuses the existing randomiser**: `randomised` on the step face
  (`ACID`), `randomised_chords` on the roll faces (`SAMPLER`, `POLYSAMPLER`, `FM`, `JUNO`, `TX81Z`, `RE-PLAYER`), driven
  each bar by the existing `DENSITY` and `SCALE` (`CHROM`) controls. The chopper keeps its slice `rerolled_slices` +
  `AMOUNT`.
- A `BARS` control (a small stepper) in the `REPEAT RANDOM` section: every `BARS` bars a **whole fresh pattern** is
  generated and plays unchanged until the next generation. E.g. `4` generates a pattern, plays it for four bars, then
  generates the next.
- Unticking `REPEAT RANDOM` commits the live pattern into the device's bank slot and marks the session dirty — the same
  outcome as a hand edit — so the evolution survives a save and a reload.
- The acid face's knob row moves up to the same screen position as the other machines' top row.

## Non-goals

- No `REPEAT RANDOM` on `DRUMS` this round.
- No new `AMOUNT` control on the non-chopper kinds — they reuse `DENSITY` + `SCALE`.
- No guide page or screenshots this round: the player checks the behaviour first, the book follows after.

## Constraints

- The re-roll stays a UI-thread, per-bar publish; the audio path still allocates nothing.
- `DeviceKind` is a catalogue: every new `match` is written out, no `_`, no `==`.
- The save file is a contract: adding a per-device `REPEAT RANDOM` flag (and, for the chopper, its `AMOUNT`) is a
  `SAVE_VERSION` bump with serde defaults.
- The face layout stays a catalogue (`layout`); the knob-row move is a geometry change pinned by the existing layout
  tests.

## Design

### State: one per-device flag

- `SharedState` gains a generic `repeat_random: AtomicBool` (default off) used by every non-drum kind. The chopper's
  existing `chopper_amount` becomes the chopper's `AMOUNT` (kept, renamed to `repeat_random_amount` if that reads
  cleaner) — the other kinds do not carry an amount, they reuse `DENSITY`.
- The chopper's `chopper_repeat_random` is replaced by the generic flag; `SavedChopper.repeat_random`/`amount` stay, and
  the non-chopper kinds gain a saved `repeat_random` defaulting off (the acid's is a new field on the base device
  half). `SAVE_VERSION` bumps; v-old documents open with `REPEAT RANDOM` off.

### The density/scale wrinkle

`DENSITY` and `SCALE` live in `PanelState` today (they drive the `RANDOM` key), not in `SharedState`, so the UI-thread
`repeat_random::Runner` — which holds a `&Rack`, not the panel — cannot read them for the non-chopper kinds. Pick one of
two resolutions and record the ruling:

1. **Mirror into `SharedState`** as per-device atomics (the chopper's `AMOUNT` is already there), so the Runner reads
   everything the same way. Cleanest for the Runner, more atomics and a larger save change.
2. **Run the non-chopper re-roll from the panel** (which owns `DENSITY`/`SCALE`), publishing to the rack exactly as the
   chopper's Runner does. Keeps the knobs where they are, but splits the re-roll between two homes.

Recommendation: (1) — one runner, one code path, and the re-roll needs no panel knowledge.

### Runner

`Runner::pump` becomes a full `match` over the non-drum kinds. For a bar wrap with the flag on:

- `Chopper` → `randomise::rerolled_slices(live, seed, amount, live.len())` (unchanged, now with the clamp).
- `Acid` → `randomise::randomised(live, seed, density, scale)`.
- `Sampler | PolySampler | Fm | Juno | Tx81z | RePlayer` → `randomise::randomised_chords(live, seed, density, scale)`.
- `Drums` → no-op.

Each publishes `Arc::new(rolled)` and is reported to the record controller as today.

### BARS: regenerate every N bars

`BARS` is a small stepper (e.g. `1` / `2` / `4` / `8` / `16`) beside `REPEAT RANDOM`. The runner keeps a per-device bar
counter (live state, not saved): when the counter reaches `BARS`, it generates a **whole fresh pattern** through the
per-kind full randomiser (`randomised`, `randomised_chords` or `randomised_slices`) and resets the counter; the bars in
between play the pattern as it is. How this sits with the chopper's per-bar `AMOUNT` mutation is the one open call:
either `AMOUNT` keeps drifting the bars between regenerations (so `BARS` = cadence, `AMOUNT` = drift, and `AMOUNT = 0`
makes each generated pattern static), or `BARS` and `AMOUNT` are alternatives the player picks between. Recommended: the
former — both live, `AMOUNT = 0` for pure regenerate-every-N.

### Untick commits

On flag-off the Runner no longer restores the bank (that already changed this round). Instead it returns a signal —
`(number, Arc<Pattern>)` of the live pattern to commit — and `main` writes it into the device's bank slot (the current
pattern) and marks the session dirty, exactly as a step edit does. The bank is the source of truth again, and the
evolved pattern is what a save persists.

### Face

- Chopper: unchanged (`REPEAT RANDOM` + `AMOUNT` in the upper row; `RESET` in the shared row's scale cell).
- The six other non-drum kinds: a `REPEAT RANDOM` toggle in the performance band's upper row (the space the chopper uses
  for `REPEAT RANDOM`), reusing `DENSITY` + `SCALE` from the shared row. No `AMOUNT`.
- Drums: nothing.

### Knob row move (acid)

The acid face's tone knob row moves up to the same y-position the other machines use for their top row, so the row sits
consistently across faces. This is a `layout` geometry change; the layout tests pin the new position and the acid face
still draws its six knobs + the performance row beneath.

## Tests that make it safe

- **Core/app re-roll:** each non-drum kind re-rolls at a bar wrap using its randomiser; `REPEAT RANDOM` off keeps the
  pattern; the bank is untouched while on and committed on untick (and dirty).
- **Chopper unchanged:** `rerolled_slices` still clamps to the slice rows; `AMOUNT` still gates how much changes.
- **Save:** the generic `REPEAT RANDOM` flag (and chopper `AMOUNT`) round-trip at the bumped `SAVE_VERSION`; v-old
  documents open with it off.
- **Face:** each non-drum face draws the `REPEAT RANDOM` toggle; the drum face does not; the chopper still has `AMOUNT`.
- **Layout:** the acid knob row sits at the other machines' top-row position; the other faces are unchanged.
- **Record:** a re-roll publish is still adopted by the record controller (no `UNDO RECORD` regression).

## What is left to the builder

- The exact `SharedState`/`SavedDevice` field names and the `SAVE_VERSION` number.
- Whether `DENSITY`/`SCALE` are mirrored into `SharedState` (recommended) or read from the panel.
- The exact upper-row geometry/id for the non-chopper `REPEAT RANDOM` toggle, and the acid knob-row y-offset.
