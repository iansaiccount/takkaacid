# The compressor and its key

> **Status: approved in conversation 2026-12-12.** The player asked for "an additional effect… compressor with a sidechain option", then
> for "the routing should just be cross strip", then for the sidechain's **own card** opened by the `SC` key listing the tracks, with
> `SELF` the same state as `SC` off and a picked compressor starting there, and for the effects picker to stay **kinds only** ("let's not
> try to do too many things in the effects selector popup — it should just be to select an effect, not an effect setting"). The routing
> key stays where phase 13 put it, by the same conversation. This is the design the plan will argue from.

## Why

Six effects, no level control. A compressor is the missing character — the one that makes a bass sit, holds a drum bus, and lets a kick
pull the whole thing down and let go. The **sidechain** is the point: compressing a strip against *another* track is the sound the
request is about, and the console has never had a signal that crosses strips.

It is cheap now in a way it was not two rounds ago: the mixer computes each strip's **post-mute, post-fader, pre-pan** signal every
block (it is the dry tap) and throws it away. The key is a copy of that, kept one block.

## Goals

1. **A seventh kind, `COMPRESSOR`.** Three knobs — `THRESH`, `RATIO`, `RELEASE` — an `ON`, and two keys: `FAST`/`SLOW` (the attack) and
   `SC` (the sidechain). No makeup knob: the fader is the makeup, and so is the send knob when the slot is sent.
2. **It compresses its own sound by default.** A freshly picked compressor has no key: it is a compressor of the strip it sits in.
3. **The `SC` key opens the sidechain card.** A list of the **tracks**: `SELF` first, then each other track by name, the current source
   lit, and `CLOSE`. Picking a row writes it and closes the card. `SELF` is the same state as `SC` off.
4. **The key is another track's output**: that strip's signal after its **fader and mute**, before its **pan**, mono. Whatever is
   inserted in the source is in the key, because the tap is at the end of that strip's channel. One block old (~11 ms at 512 samples).
5. **It works wherever a slot works**: `SEND` or `INSERT`, in a track's slots or in the rack's. A `GLOBAL` slot's list is every track,
   because the rack has no track of its own.
6. **`SAVE_VERSION` 19**: one field per slot, `sidechain`, `#[serde(default)]` = `0` = `SELF`. A source that is not in the rack on load
   is repaired to `0`.
7. **The audio callback allocates nothing.** The key taps are laid out with the mixer, and a key is a slice of one of them.
8. **The effects picker stays kinds only.** It gains no row this round; the sidechain has its own card.

## Non-goals

- **The output clip light and the master-output volume.** Asked for in the same message, agreed as the next round.
- **A makeup knob, a knee control, RMS detection, a lookahead, a filtered (high-passed) key.** Each is a taste or a version of the
  compressor; the three knobs and two keys are what the face holds.
- **A stereo key.** The key is the source strip's mono channel, before its pan.
- **Keying from the master sum**, from the rack's global-send bus, or from a slot's own send.
- **An order swap for two inserts.** They chain in the band's order today; changing the order is a face control and a routing rule.
- **Teaching `SC` to a controller**; per-drum-voice compression; a compressor that reacts to note events instead of level.

## Anti-goals

What would make this a failure even if it works:

- **A compressor that never ducks**, because the key is silent, late by the wrong amount, or read from the wrong strip.
- **A key that ignores its source's fader or mute** — pulling the kick down, or muting it, must stop the ducking; a key taken from
  before the fader would let a muted kick duck the bass.
- **A second place that answers "which track keys this".** One byte, one card, one light.
- **A hidden setting.** A sidechain that is set and not visible: the `SC` key is lit whenever a source is set, and its tip names it.
- **A file that silently turns a song's compressor into a ducker**, or a ducker into a compressor, because a number moved.
- **A lock, an allocation or a scan whose cost is not tiny on the audio path.**
- **A `SELF` with two spellings.** `0` is "no key"; a self-reference is repaired to `0` on load.

## Constraints the code imposes

- **A slot is three knobs, an `ON` and at most two keys** (`EffectKind::knobs`, `EffectKind::switches`, the band's two spare rects).
  The compressor's five controls fill that shape exactly.
- **`EffectKind`'s order is a save-file fact.** `Compressor` is appended at index 6; the existing bytes do not move, so **the kind itself
  needs no `SAVE_VERSION` bump** — the bump comes from the slot's new sidechain field, not from the catalogue.
- **An engine is mono in, stereo out** (`process(&[f32], &mut [f32], &mut [f32])`, allocated on the `reconcile` path). The compressor is
  the first engine that wants a **second input**.
- **The strip's chain** is `machine → EQ → inserts → mute → tap → fader → pan`, and `render_slot` computes `dry = pre * level * fade`
  per sample — the key tap, already there.
- **Strips render inside one block in rack order**, so a strip cannot see another's block as it is being built. The key is therefore
  the **previous** block's, which is why the buffers are double-buffered (below) — otherwise the latency would depend on whether the
  source sorts before or after the ducked strip.
- **`Device::number` is stable and never reused**; a rack position is not. The file and the slot store the **number**.
- **The band gives a kind its own row painter** (`draw_verb_row`, `draw_delay_row`, `draw_plain_row`): the compressor has two keys with
  their own words and tips, so it gets `draw_compressor_row`.
- **A card is a module with `picker_rect`/`picker_rows`/`draw`** (`device_card`, `effect_picker`), one at a time, `Escape` first.
- **The default console must not move**: the launch slots stay `REVERB`/`DELAY`, `console_default.bin` and `session_v16.json` untouched.

## Approaches

| Fork | Options | Picked, and why |
|---|---|---|
| **The compressor's five controls** | `THRESH`/`RATIO`/`RELEASE` with `FAST`/`SLOW` and `SC` · `THRESH`/`RATIO`/`MAKEUP` with **no** time controls · a single-knob "squash" | **The first.** Release is the knob you hear working, the attack is a character rather than a number, and a makeup knob duplicates the fader. The second was offered and dropped: it puts a level where a time belongs and leaves the second key painted dead. |
| **What the key listens to** | another **track's** output · the console's master sum · the rack's global-send bus | **Another track.** The player's call ("currently the routing should just be cross strip"). The master sum ducks whatever triggers it, which is a pump and not a sidechain; the global-send bus already means "this slot's send" and stealing it would be a second meaning for one bus. Cost, stated: the key is one block old and mono. |
| **Where in the source it is taken** | after the fader and mute, before the pan · before the fader · after the pan | **After the fader and mute.** So the kick's fader decides how hard it ducks and muting it stops the ducking; before the fader would duck through a pulled-down fader and through a mute. After the pan would make the key depend on where the kick sits, which is not what "how loud is the kick" means. |
| **How the key travels** | a tap per strip, double-buffered, one block old · read the strips in order (latency depends on order) · a lookahead delay inside the compressor | **The double buffer.** One number for the latency instead of two depending on which strip is which, and no delay line the compressor would have to own. Cost: one extra block of buffers (four strips × one block) and 11 ms between the kick and the duck it causes, which is shorter than the compressor's own fastest attack. |
| **How the engine is given the key** | `process(input, key, out_l, out_r)` — the wrapper's signature gains a slice · a `set_key` call before `process` | **The slice.** One call shape for every kind, `&[]` where there is no key, no state to keep in step with `set`, and the compiler makes every call site pass it. |
| **Where the source is chosen** | the `SC` key's own card · the effects picker's foot · the row's key cycling by itself | **Its own card, opened by `SC`.** The player's call: the effects picker is for choosing an effect, and this is what it says in the strongest way — a separate list of *tracks*, which is a different question from a list of effects. Cost: an eighth modal, and arming or disarming a sidechain is two clicks. |
| **What is stored** | one byte, `0` = `SELF`, otherwise the source's **device number** · the rack position · a second `SC` on/off flag beside a source | **One byte with the number.** Positions move when a rack is reordered and numbers do not. A separate on/off would be a second answer to one question: off *is* `SELF`. Cost: a source removed from the rack leaves a number nobody owns, which `sanitize` repairs to `0`. |

## The design

### The kind

```rust
// effects.rs
pub enum EffectKind { …, Compressor }        // appended: index 6, and a save-file fact
EffectKind::Compressor.knobs()   == ["THRESH", "RATIO", "RELEASE"]
EffectKind::Compressor.switches() == [
    KindSwitch { on: "FAST", off: "SLOW" },  // the attack: lit = fast
    KindSwitch { on: "SC",   off: "SC" },    // the sidechain: lit = a track keys it
]
EffectKind::Compressor.launch()  == [0.55, 0.5, 0.45]   // a comp you can hear on the first pick
```

`label()` is `"COMPRESSOR"` and `says()` is one ASCII sentence naming the three knobs and the two keys.

### The engine

`acid-core/src/compressor.rs`, mono in, stereo out, 100 % wet, nothing allocated after `new` — the shape of `shaper.rs`.

- **Detector:** peak, one-pole attack and release on `|signal|`, where `signal` is the engine's own input, or the **key** while the
  sidechain is on and the key slice is non-empty.
- **Static curve:** hard knee, `gain_db = -(1 - 1/ratio) * max(0, level_db - threshold_db)`; the gain is `10^(gain_db/20)`, applied to
  each sample. No makeup.
- **Knob maps:** `THRESH` 0…1 → 0 dB … −48 dB (right compresses more, as `DRIVE` turns right for more dirt); `RATIO` 0…1 → 1:1 … 20:1
  logarithmically; `RELEASE` 0…1 → 30 ms … 1 s logarithmically. `FAST` is a 5 ms attack, `SLOW` 35 ms.
- **`set(on, thresh, ratio, release, fast, sidechain)`**, `process(input, key, out_l, out_r)`, `is_silent()` by the `quiet`/`SILENT_RUN`
  idiom on the input (the output is proportional to it), `clear()` resets the detector.
- **A compressor with no input is silence**; a compressor whose key is active but whose input is silent outputs silence (and says so).

### State and file

```rust
// state.rs
impl EffectSlot {
    pub fn sidechain(&self) -> usize;          // 0 = SELF, otherwise a device number
    pub fn set_sidechain(&self, source: usize); // written by the card
}
// the field: sidechain: AtomicUsize
```

```rust
// persist.rs
pub struct SavedSlot { …, pub sidechain: usize }   // `#[serde(default)]` = 0
pub const SAVE_VERSION: u32 = 19;
```

`sanitize` owns the whole rule, in a pass that runs **after** `sanitize_devices` has de-duplicated and floored the numbers (a document
with `"number": 0` is repaired to a positive number, so `0` can only ever mean `SELF`): a source that is **not one of the document's
devices** becomes `0`, and a **track** slot's self-reference becomes `0`. A `GLOBAL` slot may name any device. The live session obeys
the same rule — see "A source removed while the session runs" — through **one function** that both the file and the rack's remove
path call, rather than two restatements of "is this source still there".

### The mixer

- **A tap per strip.** `render_slot` writes `dry` (post-mute, post-fader) into that strip's key buffer as it already computes it.
- **Double buffer, one block.** `Mixer` lays out `keys: [Vec<f32>; MAX_DEVICES]` and `next_keys: [Vec<f32>; MAX_DEVICES]` at `new`. Each
  block: zero `next_keys`; every strip writes its tap there; every sidechained slot reads `keys[source_position]`, which is the previous
  block; at the end the two swap. So the latency is one block for every source, whichever side of the ducked strip it is on.
- **Resolution.** `BusState` gains `numbers: Vec<usize>` (one per device, derived in `Rack::publish` from `Device::number` — one home for
  the fact). A slot's source number is looked up in that list once per block; not found, or the slot's own strip, gives `&[]`, and the
  compressor compresses its own sound.
- **The engine is fed the key.** `Engine::process` gains the slice everywhere; **a compressor uses it whenever it is non-empty**, and
  never reads a switch to decide. The mixer passes `&[]` for `SELF`, for a source that is gone, and for every kind that is not a
  compressor — so "is it sidechained" has exactly one answer and it is the slot's byte, not a second flag. `switches()[1]` is `None` for
  this kind: the row's `SC` key is a **door and a light**, drawn by the compressor's row painter from `sidechain() != 0`, not a
  `KindSwitch` state. Whatever an earlier kind left in `switches[1]` stays there, unread, as the knobs' positions do across a kind change.
- **No allocation, no lock.** Buffers at `new`; the swap is `std::mem::swap` of two `Vec`s or a rotation of the two arrays.

### The face

- **The row.** `draw_compressor_row`, like the delay's: three knobs, `ON`, and the two keys at the foot of the heading cell — `SLOW`
  (or `FAST` when lit) and `SC` (lit while a source is set). Both keys' words come from `EffectKind::switches()`; the delay's row is
  tidied in the same task to read its `FREE`/`SYNC` and `PING` words from the same place, because the catalogue already states them and
  today no view asks (`AGENTS.md`'s "a `pub fn` has a caller").
- **The `SC` key is the door and the light.** A click puts the other cards away and opens the **sidechain card** on that slot. Its tip
  says what a click does, and, when a source is set, names it: "Keyed from ACID 2."
- **The sidechain card** (`ui/sidechain_card.rs`): title `SIDECHAIN`, the slot named under it (`TRACK EFFECT 1`, `GLOBAL EFFECT 2`), one
  row per candidate — `SELF` then each **other** track by name, in rack order, `GLOBAL` rows listing every track — the current source
  lit, `CLOSE` at the foot. A row writes the byte, closes the card, and sets the session dirty. `Escape`, `CLOSE` and a click outside
  put it away; it is the first card `Escape` gives up.
- **`PanelState`** gains `sidechain_picker: Option<SlotTarget>`, included in `put_cards_away` and in the modal sweep's list of cards.
- **Tips**: `Control::Sidechain` (the card) and `Control::MixCompAttack` + `Control::MixCompSidechain` (the row's two keys), because a
  row's spare keys have their own words (`MixDelayFree`/`MixDelayPing` are the precedent).
- **The effects picker is untouched.** It still offers the kinds and the phase-13 routing key; it gains no row.

### The face's words

| Where | Before | After |
|---|---|---|
| the picker's rows | six kinds | seven, `COMPRESSOR` last |
| the compressor's knobs | — | `THRESH` `RATIO` `RELEASE` |
| the row's keys | — | `SLOW`/`FAST`, `SC` (dark until a track keys it) |
| the sidechain card | — | `SIDECHAIN`, `TRACK EFFECT 1`, `SELF`, the tracks' names, `CLOSE` |

## The tests that make it safe

- **Engine, unit** (`acid-core/tests/compressor.rs`): below the threshold it is a wire; above it the output falls by the ratio's curve;
  `RATIO` at the top is a near-limiter; a slower `RELEASE` recovers later than a fast one; `FAST` catches a transient that `SLOW` lets
  through; **the key drives the reduction while the input is quiet** (the sidechain is real, not a label); `clear()` forgets the
  detector; no NaN and no inversion at the ends of every knob.
- **Mixer** (`tests/mixer.rs`): a ducked strip's block dips while the key strip plays and recovers after it stops; the same compressor
  with `SELF` does not dip; **the source's fader** scales the ducking and its **mute** stops it; the source's **insert** is in the key;
  the latency is one block whichever strip is the source (two strips, the order swapped); a source removed from the rack falls back to
  the compressor's own sound; a `GLOBAL` slot's compressor can be keyed by a track; a compressor in `SEND` and in `INSERT` both work;
  the default console is byte-identical (`the_console_still_writes_these_bytes`).
- **File** (`tests/persist.rs`): a version-18 document opens every slot at `SELF`; a round trip carries a source; a source naming a
  missing device is repaired to `0`; a track slot naming itself is repaired to `0`; a wild number does not panic; **a device numbered
  `0` is repaired to a positive number, so `0` can only mean `SELF`**; `SAVE_VERSION` is pinned at 19; `session_v16.json` is untouched.
- **Panel** (`tests/mixer_live.rs`): the `SC` key opens the sidechain card on a compressor and does not exist on other kinds; the card
  lists `SELF` plus the other tracks by name, never the slot's own; picking a track writes the number, lights `SC`, closes the card and
  dirties the session; picking `SELF` writes `0` and unlights it; a `GLOBAL` slot lists every track; `Escape` gives up the sidechain
  card first; the card fits at 0.65× with four tracks; **removing the keying track zeroes that sidechain and unlights `SC`**, driven
  through the panel, with the session marked dirty.
- **Real time** (`tests/no_alloc.rs`): a thousand blocks with a sidechained compressor in an insert and in a rack slot, zero allocations.
- **Ears** (`EAR_TESTING.md`): the kick ducking the bass by the fader, the mute stopping it, `SELF` for a squash, a fast release that
  breathes.

## What lands with it

- `docs/guide/src/25-the-effects.md`: `COMPRESSOR` in the kinds table, its own section (the knobs, the two keys, the sidechain card, the
  one-block key, the no-makeup sentence), and a sentence on the card list.
- `docs/guide/src/20-reference.md`: the card's words (`SIDECHAIN`, `SELF`, the tracks, `CLOSE`), the row's two keys, the gesture
  ("click `SC`: the sidechain list"), and `COMPRESSOR` in the kinds it lists.
- `docs/guide/check.sh`: pins `COMPRESSOR`, `THRESH`, `RATIO`, `RELEASE`, `SIDECHAIN`, `SELF`, `FAST`/`SLOW`, the key's sentence, and a
  `gone_re` for the retired "six kinds".
- `images`: `effect-picker.png` retaken (seven rows), and a new `sidechain-card.png`; `img/README.md` rows for both.
- `plans/future/wishlist.md`: the round is recorded; a makeup/knee/lookahead entry arrives if the player wants one.
- `EAR_TESTING.md`: the compressor's ear checks.

## What is left to the builder

- The exact attack/release constants, the knob curves' end points, and the compressor's launch positions (the numbers above are the
  design's starting point, not a measurement).
- Whether the detector's peak is a plain one-pole or has a short hold, and the `says()` sentence's wording.
- The sidechain card's width and title layout, and whether `SELF` is labelled `SELF` or `NONE` on a `GLOBAL` row.
- The `SC` key's caption (two words `SC`/`SC`, or `KEY`/`KEY`), and whether the row's tip or the card carries the sentence about the
  one-block delay.
- Whether a kind change resets the sidechain byte: the design keeps it, like the knobs.

## A source removed while the session runs

**The player's call (2026-12-12): clear the byte at removal.** `sanitize` repairs a dangling source on load and on save, and the mixer falls
back to `&[]` (the compressor compresses itself) the moment the source is gone — but neither of those touches the **live** state, and
without a repair the `SC` key would stay lit with no name to give, the card would list no row for it, and the next save would silently
write `0`. That is the "hidden setting" this design forbids, so the removal does the repair:

- One rule, one function: `a_live_source(source, numbers) -> usize` (a source that names no live device is `0`; a track's own number is
  `0`), called by `sanitize` **and** by the rack when a device goes — not two restatements of "is this source still there".
- `Rack::remove` runs it over every device's two slots and the rack's two, so a removal cannot leave a key behind however it is reached
  (the card's `REMOVE`, the strip's `x`, a rack file loaded over a session).
- The session is marked dirty, so `AUTOSAVE` writes the repair the way it writes everything else, and the `SC` light goes out with the
  track. A test drives a removal through the panel and asserts both the byte and the light.

The cheaper alternative — deriving the light from "set *and* still present" — was declined: it leaves a byte in memory that the face has to
disbelieve and the next save silently drops, and "is there a sidechain" would then have two answers.

**And the ordering the builder check flagged:** the self-reference repair runs **after** `sanitize_devices` has de-duplicated and floored
the numbers, not inside `sanitize_device_mix`, or a document with duplicate numbers repairs the wrong slot.
