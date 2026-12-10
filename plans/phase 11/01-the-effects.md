# The effects — an EQ, a dub delay, and the shape a third effect will take

> **Status: approved 2026-12-10.** The player picked approach **A** (three columns in the band) in conversation; the calls marked
> *my call* below were made by the implementer and are the ones to argue with. This is the design the plan argues from.

## Why

The console has one effect. The player wants a stable of them: the words are *"I would like us to build more effects in
future"*, and this round is the first that has to prove an effect can be added without rebuilding the console around it. Two
effects go in now — a **channel EQ**, which is the thing every mix reaches for first, and a **dub delay**, which is the thing
the music this instrument plays is made of — one per strip and one global each, through the same send-and-return the reverb
already uses. The picker that chooses *which* two effects a track runs is recorded as the round after.

## Goals

1. **A 3-band console EQ in every strip**, and one on the master: low shelf, bell, high shelf, ±15 dB, with an `ON` each.
2. **A dub delay per strip and one global**: tempo-synced by default, free milliseconds on request, feedback with a filter in
   the loop, and ping-pong on the return — a send, so the dry stays where it is and the echoes ride over it.
3. **Nothing at defaults moves the sound.** Every band at 0 dB and every delay off must be *bit-identical* to phase 10's
   output; a version-15 file loads at exactly the sound it has.
4. **The band says what it is**: three columns — `REVERB`, `DELAY`, `EQ` — each with the track row over the global row, all
   four reverbs and delays visible at once rather than behind a page.
5. **An effect is a slot in principle.** The catalogue that lists the band's columns is one list, and the wishlist records
   exactly what the two-per-track picker will have to move.

## Non-goals

- **Choosing effects per track** (two per track, two global): the wishlist entry this round writes, with what would move.
- **A parametric EQ**: movable frequency and Q per band is nine knobs and a different face; this round is three gains.
- **Delay modulation, ducking, sidechain, reverse, tape modes**: one character, done well.
- Per-voice drum sends, teaching the console to a controller, solo, automation.

## Anti-goals

What would make this a failure even if it works:

- A console whose defaults are not bit-identical to phase 10's. (The EQ's bypass and the delay's skip gate are how this is
  earned, not hoped for.)
- A delay that clicks when the tempo changes or when a synced division is turned.
- An effects chain that allocates, locks or scans on the audio path.
- A face where a control cannot be reached or read at 0.65× — the band now carries three columns where it carried one.
- Two lists of effects: the band's columns, the tips and the save file must all derive from one catalogue.
- A picker-shaped round hidden inside this one: no slots, no per-track choice, until the wishlist entry's round.

## Constraints the code imposes

- **The band is 948 × 136 at 1×**, in two rows of 58. Three columns is about 316 px each: a heading, three knob cells and the
  keys. Nothing below it can move (the switch row and transport row are the face's).
- **The strip is 183 × 262 and full**: name 6…22, fader 30…140, `PAN` 144…180, sends 184…218, `PRE`/`POST` 222…238, `MUTE`
  242…258. The send row keeps its height and splits into **four** cells instead of two — the knob diameter follows the cell's
  *height*, which does not change, so the sends stay the size they are and only get narrower.
- **The strip is mono; the master is stereo.** The EQ is one instance per strip and two on the master; the delay is one mono-in
  / stereo-out line per strip, like the reverb, and one stereo on the master.
- **An effect's shape is `Reverb`'s**: parameters set once a block, `process`, `is_silent`, `clear`, everything allocated at
  `Mixer::new`/`reconcile`.
- **The save file is a contract.** `SAVE_VERSION` 16; every new field `#[serde(default)]`.
- **Catalogue rules** (`AGENTS.md`): the band's three columns are one catalogue; no `_` arm; no second list of effects anywhere.

## Approaches considered

| Fork | Options | Picked, and why |
|---|---|---|
| **Where three effects go on a band that has room for two** | A: three columns, both rows each · B: two halves, EQ on the strip · C: a paged band, one effect at a time | **A.** B is impossible — the strip has no 3-knob space left without taking the meter's or shortening the fader. C gives each control more room and is the shape the picker wants, but loses seeing reverb and delay together, which is what the player asked for. A can become C later without moving a control: the pages would hide two of the three columns. |
| **What the EQ is** | console 3-band, fixed frequencies · parametric, movable f and Q · a single tilt | **Console 3-band.** A mix's first EQ is broad strokes; parametric is nine knobs and a page per strip. The tilt is one knob and cannot fix a boxy mid. |
| **What the delay is** | a synced echo bus (send) · an insert with dry/wet · a one-knob slapback | **A synced send**, dub-style: the send amount is the mix, as the reverbs are; time in divisions by default with a `FREE` key; feedback with a tone filter in the loop; ping-pong on the return. An insert would need a `MIX` knob and hide the dry inside the effect. |
| **The delay send's routing** | pre/post the fader and mute, per send · always post | **Always post**  *(**superseded by
  [`03-the-send-tap`](03-the-send-tap.md)**, the player, 2026-12-10: both delay sends are taken at the strip's `PRE`/`POST`
  pair.)* Dub echoes follow the fader — pull a strip down and its repeats go with it. A second `PRE`/`POST` pair for the second send would need two more keys in 34 px of strip. *My call; the cost is that a pre-fader delay throw is not available this round.* |
| **Where the global EQ sits** | on each strip's sum, before the returns · after every return, before the master fader | **After every return, before the master fader**: it is the master's EQ, so it shapes the rooms and echoes too, and the fader and the ceiling stay the last things. *My call.* |

## The design

### The chain, per strip

```
machine ─► EQ (3 bands) ─► pre tap ─────────────► every send (when PRE: VERB, GLB, DLY, GDL)
                    │                                    │
                    └─► fader ─► mute ─┬─► meter (post-mute, pre-pan)
                                       ├─► VERB send (when POST) ──► strip reverb ──► wet L/R
                                       ├─► GLB send ───────────────► global reverb ─► wet L/R
                                       ├─► DLY send ───────────────► strip delay ───► wet L/R
                                       ├─► GDL send ───────────────► global delay ──► wet L/R
                                       └─► dry × pan ──► strip L/R
```

- **The EQ is at the top of the strip**, so everything downstream is EQ'd — the pre-fader reverb tap included. That is what a
  channel EQ is: the strip's own tone, before any of its routing.
- **The two delay sends are always post-fader and post-mute**, so a muted strip feeds no echoes and an orphan-free silence is
  silence. *(**Superseded by [`03-the-send-tap`](03-the-send-tap.md)**: they are taken at the strip's pair, and `PRE` is
  before the fader but after the mute — so the second half of that sentence still holds and the first does not.)*
- **The reverb's `PRE`/`POST` pair keeps its meaning** and governs the reverb send alone. *(**Superseded by
  [`03-the-send-tap`](03-the-send-tap.md)**, the player, 2026-12-10: the pair governs **all four** sends, and `PRE` is before
  the fader and after the mute.)*

### The chain, at the master

```
every strip's dry ─┐
track returns ─────┼─► master sum ─► global EQ ─► master fader ─► linked limiter ─► out
global returns ────┤        ▲
orphan returns ────┘        └──── global reverb + global delay, fed by the strips' sends at their own tap
```

- The global EQ is **after every return and before the master fader** (see the table above).
- The global delay is fed by each strip's `GDL` send, summed into one stereo line, exactly as the global reverb is fed by `GLB`.
- A global effect does not feed the other: the global reverb's wet is not sent to the global delay, and neither is fed to
  itself.

### The face

Three columns in the band, each with two rows — the track's over the global's — and the column's name above both:

```text
┌ TRACK REVERB   SIZE DAMP PRE-DLY [ON] ┬ TRACK DELAY   TIME FDBK TONE [FREE] [PING] [ON] ┬ TRACK EQ   LOW MID HIGH [ON] ┐
│ ACID 2                                │ ACID 2                                             │                           │
├ GLOBAL REVERB  SIZE DAMP PRE-DLY [ON] ┼ GLOBAL DELAY  TIME FDBK TONE [FREE] [PING] [ON] ┼ GLOBAL EQ  LOW MID HIGH [ON] ┤
└───────────────────────────────────────┴────────────────────────────────────────────────────┴───────────────────────────┘
```

- `REVERB` (`TRACK` over `GLOBAL`) is the band as it is today, squeezed to a third: `SIZE`, `DAMP`, `PRE-DELAY`, `ON`.
- `DELAY` adds `FREE` (time in milliseconds rather than divisions) and `PING` (ping-pong), as two small keys beside `ON`.
  `TIME` is a **stepped knob** while synced — a detent per division, like the waveform's — and continuous in `FREE`.
- `EQ` is `LOW`, `MID`, `HIGH` and `ON`; each gain knob is centred at 0 dB, which is the detent it snaps to.
- The **strip's send row becomes four cells**: `VERB`, `GLB`, `DLY`, `GDL`, one line of captions each, at the width 167 px
  divided by four allows. Nothing else on the strip moves.
- Every control is hit-tested at its own rect, and the whole band must be usable at 0.65×: this is the one face change the
  round makes and the picture in the book is retaken for it.

*Left to the builder:* the exact pixel split inside a column (heading width, the keys' widths, whether `FREE`/`PING` stack
beside `ON` or sit under the heading), the knob diameters the narrower send cells allow, and the `TIME` knob's detent
behaviour at 0.65×.

### The EQ

`acid-core/src/eq.rs`, one module, three bands:

- **Bands**: low shelf at **120 Hz**, bell at **1 kHz** (`Q = 0.9`), high shelf at **6 kHz** — RBJ cookbook coefficients,
  computed when a band's gain changes, not per sample.
- **Gain**: each knob is `0…1` with `0.5` at 0 dB and the ends at **±15 dB**; a knob exactly at `0.5` **bypasses the band**,
  so three centred knobs are *bit-identical* to no EQ at all and cost nothing — the same idiom as the reverb's skip gate.
  **The gain reaches the coefficients through a `Smooth`** (one per band, block rate): a recombination per block from the raw
  atomic would step the coefficients every chunk while a hand sweeps, which is a zipper on a shelf however fast the block is. A
  band is bypassed only once its *smoothed* gain has arrived at 0 dB exactly, so the bypass cannot flicker mid-drag.
- **Order**: low shelf, then bell, then high shelf.
- **State**: six floats per band; `clear()` zeroes them; an engaged band is fed the alternating `±1e-20` the reverb uses, so a
  silent input cannot leave denormals in its state.
- **Mono per strip, stereo on the master** (two instances, one per side — one `Eq` behind each channel).

### The delay

`acid-core/src/delay.rs`, a dub delay: mono in, stereo out, 100 % wet.

- **Lines**: one per side, **3.2 s** at the opened rate — long enough for the longest division (`1/2`) at the instrument's
  slowest tempo (40 BPM: one beat 1.5 s, so 3.0 s), with headroom so the read pointer never touches the write pointer. A 2 s
  line would make `1/2` at 40 BPM silently not a `1/2`, and the panel's detent would be lying; the cost is memory, and 3.2 s is
  the price of the detents being true. The length is `ramped` with a `Smooth` over ~50 ms and read with linear interpolation,
  so a tempo change or a division turn **bends** the tail rather than clicking.
- **Time**: synced to the tempo from a catalogue of divisions — `1/16`, `1/8T`, `1/8`, `1/8.`, `1/4`, `1/4.`, `1/2` — or, with
  `FREE`, **10…1000 ms**. The catalogue lives beside the delay in `acid-core` so the DSP and the panel's detents are one list.
- **Feedback**: `0…0.95`, a hard cap, so the loop gain stays below one at every frequency and a delay always decays — loud, but
  it cannot run away. Self-oscillation would need a nonlinearity in the loop (a soft-clip) and a stability test of its own, and it
  is recorded in the wishlist rather than half-done here.
- **The loop** is `line ← input + (tone-filtered(line) × feedback)`; the filter is a one-pole **low-pass** whose corner runs
  **400 Hz…16 kHz** from the `TONE` knob, plus a **fixed 120 Hz high-pass** so the repeats never muddy the bass. Dub is the tone
  control: each pass comes back darker.
- **Ping-pong**: with `PING` on, the sides cross-feed (`L ← input + R`, `R ← L`), so a mono send alternates. Off, each side feeds
  itself and a mono input stays centred.
- **`ON` off fades the return over `REVERB_DYING_MS` (50 ms) and then clears the line.** Not the reverb's instant clear, and
  not an endless ring: a repeat is a discrete event, so chopping a loud echo is the one discontinuity this effect can make, while
  a reverb's tail is diffuse enough that phase 10 could cut it dead. Fifty milliseconds is too short to hear as a fade and long
  enough not to click, and "off" still means silence within one blink. *My call; cost: one linear gain counter per delay, and the
  book's sentence for the `ON` key says "fades out over a moment" rather than "stops".*
- **Silence**: the same gate as the reverb — skipped when the send is below `SILENCE` and the tail has decayed below it, which
  is what keeps an idle delay free.
- **A tail outlives an unrelated change and fades when its own strip goes**: the orphan pool holds a slot's reverb *and* its
  delay, and both fade over `REVERB_DYING_MS`.

*Left to the builder:* the interpolation and the ramp length, the exact division list if a seventh reads better than one of the
seven, and whether the high-pass is fixed or follows `TONE`.

**Self-oscillation is not this round.** The player's answer: "self oscillation later". The cap stands, the loop cannot run away,
and `plans/future/wishlist.md` gains the entry — feedback above unity needs a soft-clip in the loop (so it settles on a level
instead of growing), a stability test, and a decision about where the level is held.

### Eco, for a machine that would rather not spare the memory

The full-size console spends about **11 MB** on delay lines — nine instances (four strips, the global one, four parked for a
device that goes and comes back) at 3.2 s × 48 kHz × two channels. The player is fine with that on the machines they use, and
asked for a switch for the ones that are not: an **`ECO ON` / `ECO OFF`** row in the settings card — where `TOOLTIPS` and
`AUTOSAVE` live, because it is a choice about the app and not about the mix — saved with the session like them.

- **Eco sizes every line at 2 s**, about **6.8 MB** across the same nine instances: a saving of roughly 4 MB.
- **Eco narrows the synced catalogue to the divisions a 2 s line can hold at the slowest tempo** — `1/16`, `1/8T`, `1/8`, `1/8.`,
  `1/4`, `1/4.` — and does not offer `1/2`. The knob skips what the mode cannot play, so no detent lies; `FREE` still reaches its
  full 10…1000 ms, because a free time is clamped to the line, which is what a free time means.
- **Toggling it reopens the stream**, the path the settings card's output picker already uses: a moment of silence, not a click,
  once, when the player asks for it. Resizing delay lines inside the callback would allocate on the audio path, which is the one
  thing this round may not do.
- It is panel state, so it travels in `SavedState` beside `autosave` and `tooltips`, not in `Mix`. The launch reads it before the
  rack's first `Mixer::new`, so a session opened in eco never allocates the big lines at all.

*My call: a settings row rather than a key on the console, because the console is the mix and this is the machine.*

### Where the state lives

`SharedState` (per device) grows, all atomics read once per block by the mixer:

| Field | Type | Meaning |
|---|---|---|
| `eq_on`, `eq_low`, `eq_mid`, `eq_high` | `AtomicBool`, three `AtomicF32` | the strip's EQ; knobs are `0…1`, `0.5` = 0 dB |
| `delay_send`, `global_delay_send` | `AtomicF32` | the two new sends, `0…1`, taken where `verb_pre` says (superseded by
  [`03-the-send-tap`](03-the-send-tap.md): every send follows the strip's one pair) |
| `delay_on`, `delay_time`, `delay_free`, `delay_feedback`, `delay_tone`, `delay_pingpong` | three `AtomicF32` (`time`, `feedback`, `tone`), three `AtomicBool` (`on`, `free`, `pingpong`) | the strip's delay |

`delay_time` holds **a knob position, `0…1`, and nothing else** — one unit, whatever the mode. Synced, the position rounds to a
detent in the division catalogue; `FREE`, it maps 10…1000 ms through the knob's curve. Turning `FREE` on therefore keeps the
*position*, not the milliseconds you had before: a synced `1/8` becomes whatever millisecond that position means, and turning
`FREE` off again lands on the nearest division to where the knob still is. One field with two meanings was the alternative and it
loses whichever setting you were not in the mode for. *My call; cost: the free-mode time is not remembered across a mode
change.*

`device::GlobalMix` grows the same two sets (the rack's EQ and its delay), beside the master fader and the master meter.

**`Parameters` does not grow.** The review of phase 10 deleted the nine mix fields from the block snapshot: the mixer reads the
console's atomics with its own per-slot ramps, because a pre/post tap needs the *ramped* value. The new effects follow that
rule — the snapshot stays the machine's patch.

### The catalogue

One catalogue lists the band's columns: `ui::mixer_panel::Effect`, `ALL = [Verb, Delay, Eq]` in the band's left-to-right order,
each answering its heading, its rects and its tips. The band draws the catalogue; a fourth effect would be a variant and a
column, and the picker's round would replace the drawing loop rather than the list. The tip catalogue (`tips::Control`) gains
an entry per column row and per key, as `AGENTS.md` requires of every control a pointer can land on.

**How far that reaches, exactly.** The band's columns, their rows, their rects and their tips derive from `Effect`. The *save
file* does not: `persist::Mix` and `persist::GlobalMix` keep bespoke fields per effect, as phase 10's `Mix` does, and their
defaults are bound to `SharedState::new` by `the_files_defaults_are_the_launch_position` (ruling T10b). A per-effect parameter
catalogue that emitted the atomics, the band and the file would be a refactor of the whole console, and this round's job is two
effects. The anti-goal below is about the *face* growing a second list of effects, not about the file being generated.

### The save file

`SAVE_VERSION` 16. `persist::Mix` grows `eq_on`, `eq_low`, `eq_mid`, `eq_high`, `delay_send`, `global_delay_send`,
`delay_on`, `delay_time`, `delay_free`, `delay_feedback`, `delay_tone`, `delay_pingpong`; `persist::GlobalMix` grows
`eq_on`, `eq_low`, `eq_mid`, `eq_high`, `delay_on`, `delay_time`, `delay_free`, `delay_feedback`, `delay_tone`,
`delay_pingpong`.

- Every field `#[serde(default)]`, so a **v15 file loads at exactly the sound it has today**: bands at 0 dB, both delays off,
  both new sends at zero.
- `sanitize` clamps the gains to ±15 dB's knob range, the sends to `0…1`, the delay's feedback to `0…0.95`, and `FREE`'s time
  to `10…1000 ms`; a NaN becomes the field's default, as phase 10's `sane` helper does.
- `SavedState` gains `eco: bool` (`#[serde(default)]`, off), beside `autosave` and `tooltips`: a switch about the app, carried
  by `main` in `session_for_disk`, not by `Mix`.
- `the_files_defaults_are_the_launch_position` grows to hold the new defaults to `SharedState::new`, and the pinned-version
  test moves to sixteen.

### Tests that make it safe

- **Unit, the EQ**: three bands at `0.5` are bit-identical (an `assert_eq!` over a block of noise, not a tolerance); a low
  shelf up boosts 100 Hz more than 1 kHz; the bell moves 1 kHz and leaves 100 Hz alone; the high shelf moves 8 kHz; `ON` off is
  bit-identical again.
- **Unit, the delay**: an impulse comes back at the division's time at 120 BPM (1/8 = 250 ms); `FREE` at 300 ms comes back at
  300 ms; feedback decays monotonically and stops below `SILENCE`; `TONE` at the dark end has less high-frequency energy in the
  third repeat than at the bright end; `PING` alternates the sides; a tempo change from 120 to 140 BPM moves the echo without a
  step in the output larger than the signal's own.
- **The mixer**: a strip's EQ shapes its dry *and* what it sends (a shelf up on the track and the send both move); a delay
  send dies with the mute; the global delay is fed by every strip's `GDL`; the global EQ sits after the returns (a return
  changes when the master shelves); a removed device's delay tail fades over 50 ms with no click.
- **"Nothing at defaults moves the sound", pinned twice**, because phase 10's Progress records a test that passed for nothing:
  `a_default_console_is_the_instrument_it_was` compares `Mixer::render` at EQ 0 dB and both delays off, sample for sample
  (`assert_eq!`, not a tolerance), against the hand-rolled reference chain the console replaced — machine, fader, pan, sums,
  limiter — which is the idiom `one_device_through_the_mixer_is_the_device_it_was` already uses; and
  `the_console_still_writes_these_bytes` compares four blocks of a fixed pattern at 48 kHz against a committed fixture of `f32`
  bits, regenerated only when the sound is *meant* to change and saying so in its own comment. The first says why it cannot
  drift; the second says it did not.
- **`tests/no_alloc.rs`** green with the EQ engaged and both delays running and fed.
- **Panel live** (`tests/mixer_live.rs`): three columns drawn with their headings; each `ON` flips its own atomic; `FREE` and
  `PING` flip theirs; the strip's four send knobs write four different atomics; `TIME` steps divisions when synced; every new
  control has a tip.
- **Persist**: a v15 file loads with the new fields at their defaults; a v16 mix round-trips; a wild mix is clamped; `eco`
  round-trips and a v15 file opens with it off.
- **Eco**: `Mixer::new` in eco allocates 2 s lines, and the panel's `TIME` knob in synced mode has six detents and not seven; a
  free time longer than the line is clamped rather than wrapping; the full mode still offers `1/2` and holds it at 40 BPM.

### Efficiency, in numbers

- The EQ is three biquads per strip — about 15 multiply-adds per sample per band — and **nothing at all** when a band is
  bypassed at 0 dB.
- The delays: **3.2 s × 48 kHz × 2 channels × 4 bytes ≈ 1.23 MB per instance**. Nine instances — four strips, one global
  and the four parked for a device that goes and comes back — are about **11 MB** (about **6.8 MB** in eco), every one laid out
  in `Mixer::new`. So the audio path allocates
  *nothing* for this round, at any point: a device added later takes a slot from a pool that already exists, and the reverb's
  per-add allocation stays the mixer's only named exception. About 20 ops per sample per instance, skipped when silent.
- Per block: one relaxed load per parameter, unchanged; the meters publish as they do today.

## What lands with it

- `docs/guide`: a new page `25-the-effects.md` (the three columns, the EQ's three bands, the delay's time/feedback/tone/ping,
  and the routing), a row in `SUMMARY.md`, the mixer page's band section rewritten, `20-reference.md`'s control table and word
  list, `check.sh`'s facts, a retaken `mixer.png` (the band changed) and a new picture of the delay column.
- `EAR_TESTING.md`: a default console that sounds unchanged, the EQ's three bands by ear, and the dub delay from a single
  repeat to a feedback throw that rings five or six times before it dies — not a runaway, which is the round after this one.
- `docs/guide/src/13-settings.md` and the settings picture gain the `ECO` row and the one sentence about what it costs.
- `plans/future/wishlist.md`: **choosing effects per track** — up to two per track and two global, from the catalogue — with
  what would have to move, and **a delay that can run away** (self-oscillation, with the soft-clip and the stability test it
  needs).

## What is left to the builder

- The exact pixel split of a column and of the strip's four send cells; the knob diameters at 0.65×.
- The EQ's coefficient set and whether the bell's `Q` is fixed or follows the gain; the delay's interpolation, its ramp
  length, and its exact division list.
- The words for the new controls, in the house style.
- Whether the delay's `TONE` is one knob or two (`TONE` plus a fixed high-pass, or a low-pass and a high-pass either side of a
  centre detent); the design says one knob and a fixed high-pass.
- Whether an orphan's delay and reverb fade together on one gain or on two.
