# The picker — two slots per strip, two for the rack

> **Status: approved 2026-12-10.** The player picked **sends over inserts** in conversation, asked again whether the track's two
> should be inserts with a dry/wet knob (answered below, and the answer stands), and approved the rest as written. The calls marked
> *my call* are the implementer's and are the ones to argue with. This is the design the plan argues from.

## Why

The console has effects but no choice: every strip runs a reverb and a delay, the rack runs one of each, and the band's columns
*are* the effects. The player wants to choose — *"an effects dropdown selector for our 2 track and 2 global effects … delay /
reverb and perhaps 3 or 4 other effects types … a standard DAW. Distortion and Chorus are 2 obvious ones."* — and wants a key
that puts the console away without hunting for `MIX`.

Two effects were enough to prove the plumbing. Four more and a picker prove the thing the wishlist has been holding a place for:
an effect is a **slot**, not a position in the console.

## Goals

1. **Two effect slots per strip and two for the rack**, each chosen from a catalogue, each a **send and return** — the player's
   pick over inserts. The strip keeps its four send knobs, and nothing at defaults moves the sound.
2. **Four new characters**: `DRIVE`, `CHORUS`, `PHASER`, `CRUSH` — six kinds with the reverb and the delay.
3. **Every kind is three knobs and an `ON`**, plus at most two switch keys, so the band's geometry is reused whatever a slot is
   set to and a picker change redraws captions rather than the face.
4. **A slot remembers one set of positions**, not one per kind: turning the picker keeps the knobs where they are, the way
   `FREE` keeps `TIME`'s position. Switching away and back does not lose your settings — it keeps the *knobs*, which for a kind
   with different captions means the positions, not the old meaning.
5. **A version-16 song opens on the same two effects with the same settings** — the migration is exact, and the console's output
   at a song's own positions is unchanged.
6. **`Tab` swaps the mixer and device views.**
7. **The audio callback allocates nothing in the render loop.** All delay lines are laid out at open, sized for the worst case; a
   kind change allocates its effect once, in `reconcile`, which is the path that already allocates.

## Non-goals

- **Inserts.** The player chose sends: an effect is fed by a send knob and returns wide, 100 % wet. A distortion is therefore a
  *parallel* bus, not a DAW insert.
- **More than two slots** per strip, or slots per drum voice.
- **The EQ as a slot.** It is the strip's tone and the master's, fixed on both rows, as it is today.
- **Per-send `PRE`/`POST`.** The wishlist keeps it; the strip's one pair governs all four sends.
- **Teaching the picker, the console or the new effects to a controller.**
- **Tempo-synced LFOs.** `RATE` on the chorus and the phaser is hertz, not divisions: the delay owns the synced territory.
- **Self-oscillation, sidechain, ducking, sequenced effects.**

## Anti-goals

What would make this a failure even if it works:

- **Two lists of kinds.** The band's columns, the picker's rows, the save file's names and each effect's captions all derive from
  one catalogue; a second list is the bug this repo has paid for twice.
- **A slot whose heading does not say what it is**, or a knob whose caption belongs to another kind.
- **A picker change that stops the music.** No stream reopen, no allocation in the render loop, and no ghost: what a slot was
  holding is *emptied* when its kind changes (see below). The one cut this console makes on a deliberate switch is named there.
- **An allocation in the render loop**, or a lock, or a scan.
- **A face where a control cannot be reached at 0.65×.**
- **A version-16 song that sounds different**, or a save that loses the two effects it had.

## Constraints the code imposes

- **The band is 948 × 136 at 1×**, three columns each with two rows; a row is a heading, three knob cells, two spare keys and an
  `ON` at the wall. That geometry does not move: six kinds fit it by construction, because every kind is three knobs.
- **The strip is 183 × 262 and full**: four send cells in the 184…218 row. Their captions are kind names today (`VERB`, `GLB`,
  `DLY`, `GDL`) and become slot names, because a slot can be any kind.
- **The strip is mono; the master is stereo.** A slot's engine is mono in, stereo out (the reverb's and the delay's shape); the
  rack's two slots are the same, fed by every strip.
- **An effect's shape is `Reverb`'s**: parameters set once a block, `process`, `is_silent`, `clear`, everything allocated at
  construction.
- **The audio path**: atomics only, no locks, no per-block allocation. `tests/no_alloc.rs` covers all six kinds live.
- **The save file is a contract**: `SAVE_VERSION` 17, every new field `#[serde(default)]`, `tests/persist.rs` pins the bytes and
  the migration.
- **Catalogue rules** (`AGENTS.md`): one list per catalogue, no `_` arm, no `==` on a catalogue enum, no positional map, no font
  glyphs, an `egui::Id` is named.

## Approaches considered

| Fork | Options | Picked, and why |
|---|---|---|
| **Is a slot a send or an insert** | a send and return · an insert in the strip's chain · a per-slot switch | **A send.** The player's pick. It is what the console already is, the face does not move, the four send knobs keep their meaning, and nothing at defaults moves. The cost, stated: a distortion is a parallel bus rather than a drive in front of the fader. |
| **What a slot remembers** | one set of three positions and two switches · a bag of parameters per kind | **One set.** A picker change keeps the knobs, which is the `FREE`/`SYNC` idiom already in this repo; a per-kind bag doubles the save file and the atomics for a feature nobody has asked for. Cost, stated: switching a slot from `DELAY` to `CHORUS` and back gives you the *positions* you left, and the delay's `TIME` division is re-derived from that position. |
| **The delay-line pool** | worst case at open (~22 MB) · sized to demand, stream reopened when a picker needs a line | **Worst case.** An instrument must not stop the music for a menu. The cost is real memory, eco halves it, and the alternative costs a moment of silence on some picks. |
| **The band's columns** | three columns: `SLOT 1`, `SLOT 2`, `EQ` · five: each slot's two rows as their own column | **Three.** The rows already are track-over-global, so three columns is where the face already is; five columns at 190 px cannot hold three knobs, a heading and a key. |
| **The picker's face** | a centred card (the device picker's shape) · a popup under the heading · a page per slot | **A card.** The house pattern exists (`device_card::Picker`) and is already modal, ticked and one row per catalogue entry; a popup under a heading that sits under the strip row would be clipped, and a page is a round of its own. |
| **The LFOs** | free-running in hertz · tempo-synced divisions | **Hertz.** A chorus is a texture; the delay is the effect that follows the tempo, and two clocks in one console is a second thing to learn. |

## The design

### The catalogue: `EffectKind`

One list. Each variant answers its label, its three knob captions, and the captions of the two switches it uses (a kind with
none uses neither rect).

| Kind | knob a | knob b | knob c | switch 1 | switch 2 |
|---|---|---|---|---|---|
| `Reverb` | `SIZE` | `DAMP` | `PRE-DLY` | — | — |
| `Delay` | `TIME` | `FDBK` | `TONE` | `FREE`/`SYNC` | `PING` |
| `Chorus` | `RATE` | `DEPTH` | `TONE` | — | — |
| `Drive` | `DRIVE` | `TONE` | `BIAS` | — | — |
| `Phaser` | `RATE` | `DEPTH` | `FDBK` | — | — |
| `Crush` | `BITS` | `RATE` | `TONE` | — | — |

`EffectKind::ALL` is the order the picker lists them and the order the file's kind index uses. The band's columns are not this
catalogue: they are the two slot positions and the fixed EQ, so a column's heading asks its row's slot what it is.

The four new characters, and what each is for:

- **`CHORUS`** — a short modulated delay, up to 25 ms, one tap per side with the right side's LFO offset so a mono send comes back
  wide. `RATE` 0.05…8 Hz, `DEPTH` the swing, `TONE` a one-pole in the wet path. The Juno shimmer, and the cheapest way to make one
  machine sound like two.
- **`DRIVE`** — a waveshaper: `DRIVE` is gain into a soft clip, `TONE` a one-pole after it, `BIAS` asymmetry (which adds even
  harmonics — the difference between a fuzz and a grinder). Fed by a send, so it sits *under* the dry: parallel distortion.
- **`PHASER`** — four first-order allpasses swept by an LFO: `RATE`, `DEPTH` the sweep's width, `FDBK` the resonance. The
  swooshing counterpart to the chorus's shimmer; stereo by offsetting the sweep per side.
- **`CRUSH`** — `BITS` quantises the sample, `RATE` holds each sample for a multiple (`1…64`), `TONE` tames the aliasing the
  crush creates. Deliberately ugly, and the one the delay's feedback loves.

### A slot, in the state

```rust
/// One effect slot: what it is, whether it runs, and the three positions and two switches every kind shares.
pub struct EffectSlot {
    pub kind: AtomicU8,              // EffectKind::index
    pub on: AtomicBool,
    pub knobs: [AtomicF32; 3],       // 0…1, the meaning is the kind's
    pub switches: [AtomicBool; 2],
}
```

`SharedState` carries `slots: [EffectSlot; 2]`, and `GlobalMix` the same two. The four sends become two per slot and keep their
shape: `sends: [AtomicF32; 2]` (into the strip's own slots) and `global_sends: [AtomicF32; 2]` (into the rack's), still ramped,
still taken at the strip's one `PRE`/`POST` tap.

**The EQ does not move**: `eq_on`, `eq_low`, `eq_mid`, `eq_high` stay on `SharedState` and on `GlobalMix` exactly as they are.

### The band

Three columns, left to right: **`SLOT 1`**, **`SLOT 2`**, **`EQ`**. Each slot column has the track's row over the rack's, and each
row draws its own slot's kind:

```
┌ TRACK CHORUS   RATE DEPTH TONE [ON] ┬ TRACK DRIVE  DRIVE TONE BIAS [ON] ┬ TRACK EQ  LOW MID HIGH [ON] ┐
│ ACID 2                              │ ACID 2                              │                              │
├ GLOBAL DELAY   TIME FDBK TONE [FREE] [PING] [ON] ┬ GLOBAL REVERB SIZE DAMP PRE-DLY [ON] ┬ GLOBAL EQ … ┤
```

- **The heading is the picker.** It reads `TRACK <KIND>` or `GLOBAL <KIND>` (the track row adds the selected strip's name under
  it, as it does today), and a click on it opens the picker for that row.
- A kind that uses no switches leaves the two spare key rects empty; the delay uses both.
- The `EQ` column is unchanged: `LOW`, `MID`, `HIGH`, `ON`, both rows.

### The picker

A centred card in the device picker's shape: a title that names the target (`TRACK EFFECT 1`, `GLOBAL EFFECT 2`), one row per
`EffectKind::ALL` entry with the current kind ticked, and `CLOSE`. Picking a row sets that slot's kind and closes the card. The
card is modal (a shield), like every other card on the panel.

`PanelState` grows `effect_picker: Option<SlotTarget>` where `SlotTarget { slot: usize, global: bool }`.

**The words.** The band's hover help is **one entry per row and per kind** — twelve, `MixTrackReverb` … `MixGlobalCrush` — chosen
at paint time by a `tips::Control::effect(kind, row)` written out over the whole cross product, so a seventh kind fails to compile
in the tips as well as in the picker. A generic sentence per slot ("its knobs mean whatever the heading says") was the cheaper
option and is worse help: a player hovering `TIME` on a delay slot should be told what `TIME` does, which is what every other
control on this face does. The heading's own tip says the picker is behind it. *My call; the cost is ten more sentences of prose.*

### Why the track's two are sends and not inserts (asked twice, answered)

"Do you think we should make the track effects as inserts too rather than sends with dry/wet knob?" — **no, for this round.**

- **The send knob already is the dry/wet.** A send feeds a 100 %-wet effect and leaves the dry at unity, so the knob is the wet
  level against the dry — what `MIX` does inside an insert. An insert adds a fourth control, and the band's rows hold exactly
  three: a fourth would either overrun the column or take a *character* knob (`TONE` from the delay, `PRE-DLY` from the reverb).
- **The strip is mono, and a slot returns stereo.** Inserted into the strip's chain, a chorus or a phaser would have to fold its
  own output back to mono — losing the width that is the reason to have it — or the strip becomes stereo from the insert onward,
  which rewrites the fader, the mute, the meter, the pre tap, the pan and every send.
- **What an insert buys is ordering**: the fader riding the processed signal, and a drive that dirties the whole channel instead of
  sitting under it. That is a different sound, not a better one, and the 303 already has a drive stage inside its own engine, so
  the console's `DRIVE` is a mix colour. The round that gives a slot a **routing switch** — the wishlist entry — is where inserts
  belong, done with the strip stereo rather than half of it.

*Cost of the call, stated: no in-line drive this round; a parallel `DRIVE` keeps the clean transient under the dirt.*

### The strip

The four send captions become **`TRK1` `GLB1` `TRK2` `GLB2`** — kind names would lie once a slot can be a chorus. The tips say the
rest, the cell geometry does not move, and the pair under them still decides where all four are taken.

### The engine

`Mixer::Slot` gains `effects: [Option<EffectEngine>; 2]`, where

```rust
/// The running instance of a slot's kind. An enum, not a box: a kind change is a move into a slot that already exists, and there
/// is no vtable on the audio path.
enum EffectEngine {
    Reverb(Reverb),
    Delay(Delay),
    Chorus(Chorus),
    Drive(Drive),
    Phaser(Phaser),
    Crush(Crush),
}
```

Each variant exposes the same four questions the mixer asks today — `set` from the slot's atomics, `process(&input, &mut l,
&mut r)`, `is_silent()`, `clear()` — so `render_slot` has one call site per slot:

```
machine → EQ → mute → tap ─┬─► send 0 ─► SLOT 1's engine ─► wet L/R
                           ├─► send 1 ─► SLOT 2's engine ─► wet L/R
                           └─► dry × pan
```

and at the master the rack's two slots sit beside the rack's EQ, after every return:

```
strips' dry + slot returns ─► rack's GLOBAL EQ ─► the rack's two slot returns ─► master fader ─► ceiling
```

*My call:* the rack's slots return **after** its EQ, so the master's tone shapes what the console's own characters sound like
before they are summed with the mix — the alternative (before the EQ) would have the rack's EQ shape the strips' returns but not
the rack's own, which is two answers to "where is the master's tone".

**A kind change** is seen in `reconcile`, whose fast path already compares slots by pointer: it also compares each slot's `kind`
atomic with the kind the built engine has, and on a difference constructs the new engine (the delay variant taking a line from the
pool). That is an allocation on a user gesture — the same exception `reconcile` already carries for a device add — and it is named
in the file. Nothing in the render loop allocates.

**The pool** is `MAX_DEVICES × 2` for the strips, `2` for the rack and `MAX_DEVICES × 2` parked for the tails of devices that go:
**eighteen lines**, about 22 MB at 3.2 s (13.8 MB in eco). A device add moves a line; a removal moves both of its lines into the
orphan beside its reverbs, where they fade over `REVERB_DYING_MS` and go back to the pool.

**When a kind changes**, the outgoing engine is `clear()`ed and dropped, and a delay's line goes straight back into the pool. That
is a **cut** — a ringing throw stops on the block the picker closes — and it is the one deliberate cut this console makes. The
alternative is a fade pool holding whole engines for `DYING_MS`: a second orphan mechanism beside the one removals use, capacity
for ten more engines, and about 3 MB more of lines, all to soften a menu interaction the player asked for and can hear coming. A
reverb stopped at once is already this console's rule for its own `ON` off; a delay stops softly because its `ON` is a key you can
press mid-throw. *My call; the cost is that swapping a slot away from a ringing delay cuts the tail, and swapping back finds the
knobs where you left them and the line empty.*

**Silence**: every engine answers `is_silent()`, and a slot whose send is shut and whose tail has died is not run — nine times the
reason now that there are eighteen lines.

### The save file

`SAVE_VERSION` 17.

```rust
pub struct SavedSlot {
    pub kind: u8,             // EffectKind index
    pub on: bool,
    pub knobs: [f32; 3],
    pub switches: [bool; 2],
}
```

`persist::Mix` loses its twelve bespoke effect fields (`reverb_*`, `delay_*`) and gains `slots: [SavedSlot; 2]`; its four sends
become `sends: [f32; 2]` and `global_sends: [f32; 2]`. `persist::GlobalMix` loses the same ten and gains the same two slots. Every
field `#[serde(default)]`, and `sanitize` clamps each knob to `0…1`, a delay's `FDBK` to `MAX_FEEDBACK`, and a kind index to the
catalogue.

**The migration is exact, and it reads the old fields off the struct.** `Mix` and `GlobalMix` keep the twelve (ten on the rack)
bespoke effect fields as **`#[serde(default, skip_serializing)]` legacy fields**: serde reads them out of a version-16 document,
the migration consumes them into the slots, and nothing ever writes them again — the same idiom `SavedDevice::from_mirror` uses to
repair a version-11 file from flat fields `SavedState` still carries. The alternative, a second `MixV16` mirror of the whole
document, is a copy of `SavedState`, `SavedDevice` and both mixes for one migration.

The mapping: slot 0 = `Reverb` with `(size, damp, predelay)`; slot 1 = `Delay` with `(time, feedback, tone)` and `(free,
pingpong)`; `sends = [verb_send, delay_send]`, `global_sends = [global_send, global_delay_send]`. A v16 song therefore opens on
exactly the two effects it had, at exactly the settings it had — pinned by rendering a migrated document and a hand-built v17 one
and comparing samples, and by a test that a document **this build writes** contains none of the twelve legacy names.

### `Tab`

`Tab` toggles the console: down when it is up, up when it is down. It is claimed in `dispatch` before egui's focus traversal can
take it, and it does nothing while a card is up (the `Escape` ladder's order: a card first, then the console). The key table in
`20-reference.md`, the `F1` card, and `check.sh` gain it.

## The tests that make it safe

- **Unit, each new effect**: `Drive` raises a sine's harmonic energy as `DRIVE` rises and `BIAS` adds even harmonics where the
  symmetric clip has none; `Chorus` moves a tone's pitch (a 1 kHz sine through the wet path has sidebands at the LFO rate, and the
  two sides differ); `Phaser` sweeps notches (the magnitude at one probe frequency rises and falls over an LFO cycle, and `FDBK`
  deepens it); `Crush` quantises to at most `2^BITS` levels and holds samples for `RATE`; every one of them is **exact silence**
  when off, and `is_silent()` after a decayed tail.
- **Unit, the slot**: a slot whose kind changes has the new engine on the next block, and the engine that was there is dropped; the
  two slots of a strip are independent; a slot's `is_silent` skips it.
- **The mixer**: a strip's slot is fed by its send and returns wide; a send shut feeds nothing; the mute takes both slots; the
  rack's slots are fed by every strip's `global_sends`; a removed device's two slot tails fade over 50 ms with no click and their
  lines go back to the pool; the pool is eighteen lines and is sized once.
- **The migration**: a v16 byte fixture (a song with both effects set away from their defaults) loads with slot 0 = `Reverb`,
  slot 1 = `Delay` and the same values, and the document renders sample-identical to the same mix built at v17 by hand.
- **The panel**: a heading click opens the picker on that row; picking a row sets that slot's kind and the band redraws with the
  new kind's captions and switches; the four sends write four different atomics; `Tab` toggles the console and does nothing while
  a card is up; the band and the strip still hit-test at 0.65×.
- **`tests/no_alloc.rs`**: green with six kinds live at once — all four strips' slots and the rack's two.
- **Persist**: a v17 mix round-trips field for field; a wild slot is clamped; a kind index past the catalogue clamps to the last.

## Efficiency, in numbers

| Kind | cost per sample | memory |
|---|---|---|
| `Reverb` | ~30 multiply-adds per side | ~200 KB |
| `Delay` | ~20 | 1.23 MB a line (eco 2 s: 770 KB) |
| `Chorus` | ~12 | ~2.4 KB |
| `Drive` | ~6 | none |
| `Phaser` | ~20 | none |
| `Crush` | ~4 | none |

Eighteen delay lines is the round's memory: about **22 MB** (13.8 MB in eco), all laid out in `Mixer::new`. Everything else is
kilobytes. A slot that is off, or whose send is shut and whose tail has died, costs nothing per block.

## What lands with it

- `docs/guide`: `25-the-effects.md` rewritten around slots (what a slot is, the picker, the six characters one by one, and what the
  sends mean now); `24-the-mixer.md`'s send row and band section follow it; `20-reference.md`'s gesture table, words and the `Tab`
  row; `13-settings.md` unchanged; `check.sh` pins the six kind names, `SLOT 1`, `Tab` and the picker's sentence; pictures: the
  band retaken with one slot on a new effect, and the picker card.
- `EAR_TESTING.md`: the six characters by ear, the picker in use, and a v16 song that must sound unchanged.
- `plans/future/wishlist.md`: **the picker's entry leaves** (this round is it), and **per-send `PRE`/`POST`** stays. Two entries
  arrive: **inserts** (a per-slot routing switch, with the face and the engine cost) and **a mix knob per slot** (the wet/dry the
  send cannot give a slot whose dry you want to keep).

## What is left to the builder

- The four effects' DSP: coefficients, ranges, interpolation, the exact harmonics of the drive and the character of each knob's
  curve. The design fixes what each is *for*, not what it sounds like.
- The picker card's geometry and the words of its rows and its title.
- The strip's four captions (`TRK1 GLB1 TRK2 GLB2` is *my call*), and whether the heading's click should say it is clickable on
  hover.
- The kind of hold the `Crush` rate is (sample-and-hold length in samples, or a rate in hertz).
- Whether the switch slots are `[AtomicBool; 2]` on every kind or only where used — the design says every kind carries them, so a
  slot's shape does not depend on its kind.
