# The inserts — a slot in the channel, and the send knob as its mix

> **Status: approved in conversation 2026-12-11.** The player asked for "the round for send/insert routing" straight after a send at
> maximum left the dry audible under a drive, picked **the mono fold** over a stereo strip, and accepted **the send knob re-read as
> the insert's mix** ("Go with your pick"). This is the design the plan argues from.

## Why

Since phase 12 an effect is a **slot**, but always a **send**: it sits beside the channel, is fed by a send knob, returns 100 % wet at
the master, and never touches the dry. That is right for rooms and echoes and wrong for dirt. A `DRIVE` sent sits *under* the dry —
the player's own report was that at a send of maximum the dry is still the loudest thing — and the fader never rides the processed
signal. The wishlist has held **inserts** since phase 10, and the picker's design named this round: *"the round that gives a slot a
routing switch is where inserts belong"*.

## Goals

1. **A slot is either `SEND` or `INSERT`.** `SEND` is what every slot is today, unchanged. `INSERT` puts the slot **in the channel**.
2. **An insert sits after the strip's EQ and before its mute.** The fader rides the processed signal — so a fader at zero is **silence**, which is the opposite of a `PRE` send and is the point of the switch — the mute silences it, the meter reads it, and the strip's one `PRE`/`POST` tap sees it, so a send taken from that strip carries the inserted sound. The engine is fed **before** the fader, so pulling the fader down does not stop a tail: it is there when the fader comes back.
3. **The send knob becomes the insert's wet/dry mix** in `INSERT` — one control, two readings, the `FREE`/`SYNC` idiom the console
   already teaches. The face gains no knob, and the strip's four send cells keep their captions.
4. **A version-17 song opens with every slot `SEND`** and sounds exactly as it did; the v16 migration is untouched.
5. **The audio callback allocates nothing.** The insert reuses the engine the slot already owns; only the routing byte is new.

## Non-goals

- **A stereo strip.** The insert's stereo return is folded to mono this round (see the approach table for the cost).
- **Inserts on the rack's two slots.** They are fed by every strip's `global_sends` and sit at the master; there is no one channel to
  insert into. The card offers no routing key on a `GLOBAL` row, and a file that says otherwise is repaired on load.
- **A per-slot mix knob separate from the send.** The send cell *is* the mix when the slot is inserted.
- **Inserting the EQ**, per-drum-voice inserts, teaching routing to a controller, more than two slots.

## Anti-goals

What would make this a failure even if it works:

- **An insert that also sends.** A slot has one routing; the send path of an inserted slot is dead, and the rack's sends never reach it.
- **A routing change that clicks or leaves a ghost.** One `Smooth` per slot blends the engine's input from the tap to the channel and its
  output from the return to the channel, so the same sound moves from one destination to the other; a tail from the send path is not cut
  and does not arrive as a stale echo either.
- **A strip that goes silent because an effect is switched off.** `ON` off on an inserted slot is a **bypass**: the wet gain is 0 and the
  dry passes at unity, so the strip is the strip without that effect — never silence at a mix of 1.
- **A second list of routings.** `Routing` is one catalogue with `ALL`, `index`, `from_index` and `label`, exactly like `EffectKind`.
- **A save that loses a routing**, or a wild routing byte that panics or silently changes a song.
- **A face where the mode is invisible.** A slot that is inserted says so where its kind is printed; a hidden mode is a knob whose
  meaning the player cannot see.
- **A send knob that lies.** Its tip says what it is for the slot it belongs to.

## Constraints the code imposes

- **The engines are mono in, stereo out** (`Engine::process(&[f32], &mut [f32], &mut [f32])`), and the strip is mono until the pan.
- **The strip's chain** is `machine → EQ → (tap) → dry × fader × pan`, with the mute a ramp and the meter post-mute; the inject point is
  between the EQ and the mute.
- **The rack's slots** are rendered by `render_rack` from the summed `global_sends`; they have no channel.
- **The heading's key row is full on a delay** (`SYNC` and `PING` share it side by side), so a third key does not fit at 0.65×.
- **The picker card** is per-slot, already modal, and already the surface that answers "what is this slot".
- **The send amount is a `Smooth` per slot** (`effect.send`), which is what the mix needs anyway.
- **The save file is a contract**: `SAVE_VERSION` 18, every new field `#[serde(default)]`, `tests/persist.rs` pins the bytes.
- **Catalogue rules** (`AGENTS.md`): no `_` arm, no `==` on a catalogue enum, no positional map, no font glyphs, a named `egui::Id`.

## Approaches

| Fork | Options | Picked, and why |
|---|---|---|
| **Where the insert sits** | after the EQ, before the mute · after the fader · before the EQ | **After the EQ, before the mute.** The strip's tone shapes what the insert processes, the fader rides it, and the mute and meter see it. After the fader would leave the fader out of the processed sound; before the EQ would make the EQ's order depend on routing. |
| **The insert's width** | fold its stereo return to mono · make the strip stereo from the insert onward | **Fold to mono.** The stereo strip re-argues the mute, the meter, the pan, the tap and all four sends, and each send would have to fold a stereo tap back down anyway for a mono-in engine. The cost, stated: an inserted `CHORUS` or `PHASER` loses the width that is why you would pick it — they remain available as sends, where the width is the point. The stereo strip was the wishlist's next entry until the player dropped it, so the mono fold is the design, not a stage. |
| **The control** | a fourth knob on the row · the send knob re-read as the mix · a mix key | **The send knob.** The row has no room for a fourth knob at 0.65×, the send already has a `Smooth`, and the console already teaches one control with two readings (`FREE`/`SYNC`, where `TIME` is a division in one mode and a time in the other). The cost, stated: a knob's meaning now depends on its slot's routing, so the tip must say which it is and the band must show the mode. |
| **Where the switch is** | a third spare key per row · the picker card · a key on the strip | **The picker card.** It is the "what this slot is" surface, a setup choice like `COLOUR`/`ROLE`/`KIT` (not a performance one), and the heading's key row is full on a delay. The cost: the mode is one click away, so the heading prints it — a track row's second line reads `ACID 1 (INSERT)` and only `ACID 1` in `SEND`. |
| **What a routing change does to the tail** | clear the engine · blend one engine between the two paths | **Blend.** The slot owns one engine, so it cannot be fed from the tap and the channel at once; what it can do is move: its input switches at the block boundary and its output is taken `1 - gain` to the return and `gain` to the channel, by one `Smooth` per slot over the mute's short ramp. Nothing is cleared, so the tail the player was hearing continues into the channel instead of being cut, and there is no hole to fall into while a room's pre-delay or a chorus's lag arrives. The cost, stated: flipping a ringing send into the channel does not cut it — the repeats come back at the insert's mix rather than fading away (a *kind* change still clears, in `reconcile`). |

## The design

### A slot's routing

`effects::Routing` — a second catalogue beside `EffectKind`, with the same shape so nothing new has to be learned:

```rust
pub enum Routing { Send, Insert }          // ALL, index, from_index, label -> "SEND" / "INSERT", says
```

`state::EffectSlot` gains `routing: AtomicU8` (the catalogue's index, like `kind`), with `routing()` and `set_routing()`.
`device::GlobalMix`'s slots carry it too, because they are the same type — and it is **always `Send`** there: `sanitize` repairs a file
that says otherwise, and the mixer ignores it.

### The channel

```
machine ─► EQ ─► [SLOT 1 insert] ─► [SLOT 2 insert] ─► mute ─► meter ─► tap ─► fader ─► pan
```

- Each insert is `wet = engine(mono input)`; the engine is the one the slot already owns, so nothing is built on a routing change.
- The return is folded: `wet_mono = 0.5 * (wet_l + wet_r)`.
- The mix is the strip's send knob for that slot, already smoothed: `out = dry * (1 - mix) + wet_mono * mix`.
- In column order, slot 1 then slot 2, so two inserts are a chain and the band's left-to-right order is the signal's order.
- `mix == 0` or `ON` off is a **bypass**: the wet gain is 0 and the dry passes at unity, so an inserted slot that is switched off leaves the
  strip exactly as it was — never silence at a mix of 1. An `ON` slot whose engine has nothing to say yet (a delay between repeats, a
  room whose tail has died) contributes silence and the dry is still scaled by `1 - mix`: that is what a wet/dry mix *is*.
- The tap sees the inserted dry — a send taken from that strip carries the processed sound, at `PRE` or `POST` as the pair says.

### A routing change

The routing byte is read once a block. The slot owns **one engine** and an engine is a *block* of work, so a flip is a move rather than a second
path: the engine's **input switches at the block boundary** (the tap in `SEND`, the channel after the EQ in `INSERT`), and its **output
moves** from the master return to the channel over the same short ramp the mute uses — one `Smooth` per slot gives the return `1 - gain`
and the channel's wet `gain`. The engine is **not** cleared, so the sound the player was hearing carries on into its new place: there is
no hole to fall into while a room's pre-delay or a chorus's lag arrives, and no stale echo either. A *kind* change still clears, in
`reconcile`, exactly as before. Nothing is allocated.

### The face

- **The picker card** gains one key below the kind rows: **`SEND` / `INSERT`** (lit = `INSERT`), which toggles that slot's routing and
  leaves the card open — it is a mode, not an answer, so the player can watch the row change behind it. On a `GLOBAL` target the card
  has no routing key: the rack's slots cannot be inserted, and the card's title already says which row it is.
- **The heading** prints the mode where the strip's name goes: `ACID 1 (INSERT)` in `INSERT`, and plain `ACID 1` in `SEND`. The global
  row never says it. At 0.65× the second line has room for it; `text::fit` is the guard if a long name plus the marker overruns.
- **The send cell's tip** gains a computed line that says what that knob is *now*: "Sent: how much of this strip goes into its first
  slot, which is fully wet" or "Inserted: the mix of its first slot — left is dry, right is the slot alone".
- **The strip's captions do not change** (`TRK1` … `GLB2`): they name slots, and a routing is a mode of a slot, not a new slot.

### The file

`SAVE_VERSION` 18. `SavedSlot` gains `routing: u8`, `#[serde(default)]` = `SEND`, so a version-17 document opens with every slot
sending and sounds as it did. `sanitize` clamps a routing index past the catalogue to `SEND` and repairs `INSERT` on a `GlobalMix` slot
to `SEND`; a document this build writes carries the routing on every slot, including the rack's (always `SEND`).

### The tests that make it safe

- **Unit, the channel**: an inserted drive at mix 1 replaces the dry (a fader move changes the level of the *processed* sound; a fader at
  zero is silence, because the fader is after the insert — while a `PRE` send is the one that still sounds at a fader of zero); at mix 0 the
  dry is untouched; `ON` off is a bypass (the block equals the same strip with the slot sent and its send shut); the mute takes an insert;
  the EQ is before it; the insert is mono (`l == r`); the inserted slot's send path is dead; a send taken from the strip carries the inserted
  sound; and the engine is still fed at a fader of zero, so a delay's tail is there when the fader returns.
- **Unit, the flip**: a routing change keeps the tail (the ringing line comes back at the insert's mix, not cut), does not click (the
  largest sample-to-sample step around the flip is no larger than the steady one), and two inserted slots chain in column order.
- **The rack**: a `GlobalMix` slot ignores `INSERT`; a file that says `INSERT` on a rack slot loads as `SEND`.
- **The file**: a v18 round-trip field for field; a v17 document opens all-`SEND`; a wild routing byte is `SEND`; the v16 fixture and
  `the_console_still_writes_these_bytes` are untouched.
- **The panel**: the card's key toggles and keeps the card up; the heading says `(INSERT)` on a track row and never on the global one;
  the send knob writes the mix when its slot is inserted and the send amount when it is sent; the foot of the card still fits 0.65×.
- **`tests/no_alloc.rs`**: an inserted slot renders a thousand blocks at zero allocations.

### What lands with it

- `docs/guide`: `25-the-effects.md` gains a routing section (what an insert is, where it sits, the knob's second reading, the mono
  fold's cost, that the rack cannot insert); `24-the-mixer.md`'s send section notes the mix reading; `20-reference.md`'s card words and
  the heading's marker; `check.sh` pins `INSERT`, `SEND` and the `(INSERT)` marker, and guards the retired claim that a slot has no
  routing. Pictures: the picker card retaken with its routing key, and the band with a track slot inserted (the heading's marker).
- `EAR_TESTING.md`: an inserted drive by ear — the attack the dry gives up, the fader riding the dirt, mix at the left for a parallel
  sound without moving the slot back to `SEND`.
- `plans/future/wishlist.md`: **inserts leave**; **a stereo strip** arrives (what it would move, and why the mono fold came first);
  **a mix knob per slot** leaves, recorded as answered by the send knob's second reading.

## What is left to the builder

- The ramp's length and shape for a routing change, and where the two gains snap to their targets.
- The fold's gain (`0.5 + 0.5` or equal-power).
- The card's wording for the routing key and whether `SEND` lit or `INSERT` lit reads better.
- The exact `(INSERT)` marker text, how it is computed per column (the EQ's heading shares the track row's `name` and is not routed), and
  where `text::fit` may have to win on a long name.
- Whether an inserted slot's `SEND` key should be greyed or read `SEND` lit — the face's call.

### Settled by the builder check, 2026-12-11 (recorded here as the author's calls)

A fresh builder read this design against the code and raised three questions; each is answered above, and the answers moved the design:

- **The fader rides the insert, and the safety net had it backwards.** The test list said a fader of zero still sounded, which is the
  signature of the wiring the approach table rejects. The insert is before the mute *and therefore before the fader*: a fader of zero is
  silence, and a `PRE` send is the one that sounds there. The engine is fed before the fader, so a tail survives a fader pull.
- **`ON` on an insert is a bypass, not silence.** With the mechanical wiring, `ON` off at mix 1 would have made the *strip* silent. It is
  written down now: off means the wet gain is 0 and the dry passes at unity.
- **A routing flip blends one engine between two paths; it does not clear.** Clearing could not be reconciled with "no click, no ghost" on
  a single engine. The engine keeps its state and its input and output move over the mute's ramp, so the tail the player was hearing
  continues into the channel — the flip is the sound changing *place*, not being cut.
