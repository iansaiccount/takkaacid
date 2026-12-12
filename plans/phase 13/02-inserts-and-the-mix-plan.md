# The Inserts Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.
> Steps use `- [ ]` checkboxes.

**Goal:** give an effect slot a **routing** — `SEND`, which is what every slot is today, or `INSERT`, which puts it in the channel
after the strip's EQ and before its mute — with the strip's send knob re-read as the insert's wet/dry mix, at `SAVE_VERSION` 18.

**Architecture:** `effects::Routing` is a second catalogue beside `EffectKind` (`SEND`/`INSERT`, `ALL`/`index`/`from_index`/`label`);
`state::EffectSlot` carries it as an atomic, and `persist::SavedSlot` writes it. In the mixer a strip's two slots each get a path: a
send (the existing one — a smoothed amount into a 100 %-wet engine whose return is summed at the master) or an insert (the engine run
over the strip's channel after the EQ, its stereo return folded to mono, and mixed with the dry by that same knob). A routing change
clears the engine and crossfades the two paths with one `Smooth` per slot. The rack's two slots are always `SEND`: they are fed by every
strip's global send and have no channel. The panel chooses the routing in the picker card and prints the mode on the row's heading.

**Tech Stack:** Rust 2024, `acid-core` (DSP), `acid-app` (egui 0.37 / eframe, cpal, midir, serde), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 13/01-inserts-and-the-mix.md` — read it first. Its approach table is the record of the player's decision (the mono
fold, the knob as the mix, the card as the switch, a clear on a routing change) and states each cost. Where this plan is silent, that
design's *What is left to the builder* decides.

## Global Constraints

- **The default console does not move.** Every slot is `SEND` at launch, so a fresh session is byte-identical in sound:
  `the_console_still_writes_these_bytes` against `tests/fixtures/console_default.bin` stays green, untouched, in every task.
- **A version-17 song opens with every slot sending** and sounds exactly as it did. `tests/fixtures/session_v16.json` is a real
  version-16 document and is never regenerated; the v16 fold is not touched.
- **`SAVE_VERSION` 18.** Every new field `#[serde(default)]`; `tests/persist.rs` pins the bytes and the migration.
- **No allocation in the render loop.** The insert uses the engine the slot already owns; the per-sample knob buffer is laid out in
  `Mixer::new`. `tests/no_alloc.rs` covers an inserted slot.
- **One catalogue per kind of thing.** `Routing` is `ALL` + `index` + `from_index` + `label`, no `_` arm, no `==` on it, no positional
  map; the strip's four send captions keep naming slots.
- **The rack's two slots are never inserted.** They have no channel; the mixer ignores a routing byte on them and `sanitize` repairs a
  file to `SEND`.
- **The mode is visible.** A slot that is inserted says so on its row's heading; a knob whose meaning changes says so in its tip.
- **Catalogue rules** (`AGENTS.md`): no font glyphs, a named `egui::Id` for every new control, every pointer-landable control has a
  `tips::Control` entry, every new `pub fn` has a caller.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`,
  plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes the spec implies and no single task's tests would otherwise catch. Each has its test named in the task that owns it.

1. **A version-17 song after the upgrade.** It must open with every slot sending and sound identical — Task 1's migration test and
   Task 2's "a sent slot is byte-for-byte what the suite already pins".
2. **The insert's place in the chain.** The fader rides it, the mute takes it, the meter sees it, and a send taken from that strip
   carries it — Task 2.
3. **A routing change under a ringing tail.** No ghost of the send path, no click, and the insert starts from its knobs — Task 3.
4. **The rack's two slots.** A routing byte that must never be honoured, from the mixer and from a file — Tasks 1 and 2.
5. **The mode at 0.65×.** The heading's marker and the card's extra key must still fit and hit — Task 4.

---

### Task 1: A slot's routing, and the file at 18

**Why this is one task.** The catalogue, the state and the file must agree that a slot has a routing, and the change is *silent*: every
slot is `SEND`, so nothing sounds different until Task 2 gives `INSERT` a meaning. Proving that silence is the task — the console's
fixture and the v16 document are the evidence.

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs` (`Routing`)
- Modify: `rust/crates/acid-app/src/state.rs` (`EffectSlot::routing`)
- Modify: `rust/crates/acid-app/src/persist.rs` (`SAVE_VERSION` 18, `SavedSlot::routing`, the mapping, `sanitize_slot`)
- Test: `src/effects.rs` (module tests), `tests/persist.rs`

**Interfaces:**

```rust
// acid_app::effects
pub enum Routing { Send, Insert }
impl Routing {
    pub const ALL: [Routing; 2];
    pub fn index(self) -> usize;
    pub fn from_index(index: u8) -> Routing;   // clamps past the end, like EffectKind::from_index
    pub fn label(self) -> &'static str;        // "SEND", "INSERT"
}

// acid_app::state
impl EffectSlot {
    pub fn routing(&self) -> Routing;
    pub fn set_routing(&self, routing: Routing);
}

// acid_app::persist
pub struct SavedSlot {
    pub kind: u8,
    pub routing: u8,        // Routing::index, `#[serde(default)]` = 0 (SEND)
    pub on: bool,
    pub knobs: [f32; 3],
    pub switches: [bool; 2],
}
pub const SAVE_VERSION: u32 = 18;
```

- [ ] **Step 1: Write the failing tests**

In `src/effects.rs`'s tests, beside the kind catalogue's:

```rust
#[test]
fn the_routing_catalogue_is_two_and_never_panics_on_a_byte() {
    assert_eq!(Routing::ALL, [Routing::Send, Routing::Insert]);
    assert_eq!(Routing::Send.label(), "SEND");
    assert_eq!(Routing::Insert.label(), "INSERT");
    for routing in Routing::ALL {
        assert_eq!(Routing::from_index(routing.index() as u8), routing);
    }
    assert_eq!(Routing::from_index(200), Routing::Send);
    // `Send` is index 0 because the file's `#[serde(default)]` is 0: a version-17 document has no routing field, and 0 has to be the
    // default the console has always had. Pinned in values, like the kind order is.
    assert_eq!(Routing::Send.index(), 0);
}
```

In `src/state.rs`'s tests (or beside `EffectSlot`):

```rust
#[test]
fn a_fresh_slot_sends() {
    // A slot nobody has touched is a send: that is the console every song was written on.
    assert_eq!(EffectSlot::new(EffectKind::Reverb).routing(), Routing::Send);
    assert_eq!(EffectSlot::default().routing(), Routing::Send);
}
```

In `tests/persist.rs`:

```rust
#[test]
fn a_v17_document_opens_with_every_slot_sending() {
    // The routing is new at 18, and a song written at 17 never had one: it must open sending, which is what it was.
    let mut state = SavedState::default();
    state.devices = vec![SavedDevice::from_mirror(&state)];
    let mut document = serde_json::to_value(&state).expect("a document");
    document["version"] = serde_json::json!(17);
    document["devices"][0]["mix"]["slots"][0]
        .as_object_mut()
        .expect("a slot")
        .remove("routing");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), serde_json::to_vec(&document).unwrap()).unwrap();
    let opened = load_or_default(dir.path());
    for slot in opened.devices[0].mix.slots.iter().chain(&opened.global.slots) {
        assert_eq!(slot.routing, Routing::Send.index() as u8);
    }
}

#[test]
fn a_wild_routing_byte_is_a_send() {
    let mut state = SavedState::default();
    state.devices = vec![SavedDevice::from_mirror(&state)];
    let mut document = serde_json::to_value(&state).expect("a document");
    document["devices"][0]["mix"]["slots"][0]["routing"] = serde_json::json!(200);
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), serde_json::to_vec(&document).unwrap()).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.devices[0].mix.slots[0].routing, Routing::Send.index() as u8);
}

#[test]
fn a_rack_slot_never_inserts() {
    // The rack's two slots are fed by every strip's global send; they have no channel to sit in, so a file is repaired rather than
    // honoured.
    let mut state = SavedState::default();
    state.devices = vec![SavedDevice::from_mirror(&state)];
    let mut document = serde_json::to_value(&state).expect("a document");
    document["global"]["slots"][0]["routing"] = serde_json::json!(Routing::Insert.index());
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), serde_json::to_vec(&document).unwrap()).unwrap();
    let opened = load_or_default(dir.path());
    assert_eq!(opened.global.slots[0].routing, Routing::Send.index() as u8);
    assert_eq!(opened.global.slots[1].routing, Routing::Send.index() as u8);
}
```

- [ ] **Step 2: Run them to fail** — `cannot find enum Routing`, `no field routing`, `no method named routing`.

- [ ] **Step 3: Implement**

`effects::Routing` written out in full: `ALL`, `index` (position in `ALL`), `from_index` (clamped), `label`, and a `says` sentence if
the tips need one. `EffectSlot` gains `routing: AtomicU8`, initialised to `Routing::Send.index()`, with `routing()`/`set_routing()`
reading and writing it like `kind` does. `SAVE_VERSION` 18; `SavedSlot.routing` with `#[serde(default)]`; `saved_slot`/`apply_slot`
carry it; `sanitize_slot` clamps it with `Routing::from_index` and, for a `GlobalMix` slot, writes `SEND` back; a `Mix`/`GlobalMix`
default writes `SEND` on every slot, so the file is honest about the rack's two.

- [ ] **Step 4: Gates as the Global Constraints, and prove the silence** — `the_console_still_writes_these_bytes` and the v16 migration
  tests (`a_v16_song_opens_on_the_same_two_effects`, `the_slots_survive_a_round_trip`) pass with no edit to their fixtures.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(persist): a slot's routing, at SAVE_VERSION 18"
```

---

### Task 2: The insert — a slot in the channel

**Why this is one task.** The inject point, the mix, the fold and the gating are one path through one function: half of them is a slot
that sounds when it should not, or one that does not sound when it should. The flip is Task 3 because it is a *transition*, and a
transition tested together with a steady state hides which one broke.

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`StripEffect`, `render_slot`, `render_rack`'s guard)
- Test: `tests/mixer.rs`, `tests/no_alloc.rs`

**Interfaces:** internal to `audio::mixer` (no new public API). `StripEffect` grows:

```rust
struct StripEffect {
    engine: Option<Engine>,
    send: Smooth,          // the knob's amount — the send's level, or the insert's mix
    mix: Vec<f32>,         // that smoother's per-sample value for this block, laid out in `Mixer::new`
    routing_gain: Smooth,  // 1 while inserted, 0 while sent: the crossfade Task 3 ramps
    inserting: bool,       // the routing the engine last saw
    input: Vec<f32>, wet_l: Vec<f32>, wet_r: Vec<f32>,
    feeding: bool, runs: usize,
}
```

- [ ] **Step 1: Write the failing tests** (in `tests/mixer.rs`, which owns `rack_of`, `RATE`, `MAX_BLOCK`, `peak_of`)

```rust
#[test]
fn an_inserted_slot_replaces_the_dry_after_the_fader() {
    // The insert is in the channel before the mute and so **before the fader**: at a mix of 1 the strip *is* the effect, and a fader of
    // zero is silence. A `PRE` send is the one that still sounds at a fader of zero — that contrast is what this round is for.
    let render = |routing: Routing, mix: f32, fader: f32| -> f32 {
        let rack = rack_of(1);
        let state = Arc::clone(&rack.devices()[0].state);
        rack.set_transport(Transport::Playing);
        state.sends_pre.store(true, Ordering::Relaxed); // the send side of the comparison is a PRE send
        state.volume.set(fader);
        state.slots[0].set_kind(EffectKind::Drive);
        state.slots[0].set_on(true);
        state.slots[0].set_routing(routing);
        state.sends[0].set(mix);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        for _ in 0..12 {
            mixer.render(&mut l, &mut r);
        }
        peak_of(&l)
    };
    assert_eq!(
        render(Routing::Insert, 1.0, 0.0),
        0.0,
        "the fader is after the insert: a fader at zero is silence"
    );
    assert!(
        render(Routing::Send, 1.0, 0.0) > 0.01,
        "and a PRE send is the one that sounds there"
    );
    assert!(render(Routing::Insert, 1.0, 1.0) > 0.01, "at a normal fader the insert sounds");
    assert!(
        render(Routing::Insert, 1.0, 0.5) < render(Routing::Insert, 1.0, 1.0),
        "and the fader rides the processed sound, not only the dry"
    );
}

#[test]
fn an_inserted_slot_that_is_off_is_a_bypass() {
    // `ON` off on an insert means "the strip without this effect", never silence: the wet gain is 0 and the dry passes at unity. The
    // mechanical wiring — `out = dry*(1-mix) + wet*mix` with the engine silenced — would mute the strip at a mix of 1, which is the one
    // thing an `ON` key must not do.
    let render = |on: bool| -> f32 { /* Drive, inserted, mix 1, fader 1, `on` as given */ };
    let stopped = render(false);
    let reference = /* the same rack with the slot never switched on and the send shut: the strip itself */;
    assert!(
        (stopped - reference).abs() < 1e-6,
        "an off insert is the strip itself: {stopped} against {reference}"
    );
    assert!(render(true) > stopped, "and switched on, it is heard");
}

#[test]
fn an_inserts_mix_is_the_send_knob() {
    // At the left the dry is untouched; at the right the slot's processed sound replaces it.
    let dry = /* … same rack, Drive, insert, mix 0.0, fader 1.0 … */;
    let wet = /* … mix 1.0 … */;
    assert!((dry - 0.1002).abs() < 0.01, "mix at the left is the dry alone: {dry}");
    assert!((wet - dry).abs() > 0.02, "and at the right the processed sound is what is heard");
}
```

and, in the same file, for the chain's order and the boundaries: `the_mute_takes_an_insert`, `the_insert_sits_after_the_eq` (an EQ cut
changes the inserted output, and the dry path with it), `an_insert_is_mono` (`l == r` with a `Chorus` inserted — the fold), and
`a_sent_slot_is_what_it_was` (a `Send` slot's block equals the same rack before this round, i.e. the existing send tests keep passing
with the routing byte at `Send`).

- [ ] **Step 2: Run them to fail** — the insert tests sound like a send (silent at a fader of zero) or fail to compile on
  `set_routing`/`Routing`'s use in the test.

- [ ] **Step 3: Implement** in `render_slot`, in this order:

1. `render_mono(frame)` (as today), then the EQ (as today).
2. **The insert pre-pass**: for each of the strip's two slots in column order, if `slot.routing() == Insert`, compute the block's
   per-sample knob value into `effect.mix[..n]` (one `send.process` call per sample — the send path's own value), run the engine over
   `frame[..n]`, fold `0.5 * (wet_l + wet_r)`, and mix into `frame[i]`. The **wet gain** is `mix` when the slot is `ON` and 0 when it is not
   (`ON` off is a bypass — the dry passes at unity); the **dry gain** is `1 - wet gain`, so an `ON` slot whose engine is silent still
   scales the dry by `1 - mix`, which is what a mix means. A slot at `mix == 0` or off contributes nothing — but its engine is still
   **run** while it holds something, because a delay's fade and its clear live in `process` and skipping them would freeze the line
   (found in review; `an_inserted_delays_off_clears_the_line`).
3. The per-sample loop as today — dry, mute, tap, sends — except that a slot whose routing is `Insert` is **not** fed: its
   `effect.input[i]` stays 0 and `feeding` stays false, and in the returns loop it is not summed (it already contributed to `frame`).
4. The returns for the `Send` slots, as today.

`render_rack` is unchanged and reads no routing: the rack's slots are always sends (`filters` on `GlobalMix`'s slots never run the insert
path — assert it with `an_inserted_rack_slot_is_ignored`, which is a test of the mixer's guard even if `sanitize` already repaired the
file).

- [ ] **Step 4: Gates**, plus `tests/no_alloc.rs` with one slot inserted and mixing (a thousand blocks, zero allocations), and the
  existing send tests untouched.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(mixer): a slot in the channel — an insert after the EQ, before the mute"
```

---

### Task 3: The flip — no ghost, no click, and two inserts in order

**Why this is one task.** Both are about a block that is not a steady state: a routing change is a transition, and two inserts are a
sequence. The tests are about what is *not* heard (an old tail, a step at the seam) and what order is heard.

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`render_slot`'s flip handling, `routing_gain`)
- Test: `tests/mixer.rs`

**Interfaces:** none public. `StripEffect::inserting: bool` is the last routing the engine saw; `routing_gain: Smooth` is the crossfade.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_routing_change_keeps_the_tail_and_moves_it() {
    // One engine, two destinations. Flipping a ringing send into the channel does not cut the throw — its repeats come back at the
    // insert's mix — and it does not click: the engine's input switches at the block boundary and its output is taken `1 - gain` to the
    // return and `gain` to the channel over the mute's ramp. A *kind* change is what clears, in `reconcile`.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.sends_pre.store(true, Ordering::Relaxed);
    state.slots[1].set_kind(EffectKind::Delay);
    state.slots[1].set_on(true);
    state.sends[1].set(1.0);
    state.slots[1].set_knob(1, 0.8); // a long throw
    state.volume.set(1.0);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r); // build the throw
    }
    assert!(peak_of(&l) > 0.01, "the throw has to be ringing");
    state.slots[1].set_routing(Routing::Insert);
    let mut steps = 0.0f32;
    for _ in 0..4 {
        mixer.render(&mut l, &mut r);
        steps = steps.max(l.windows(2).map(|p| (p[1] - p[0]).abs()).fold(0.0, f32::max));
    }
    assert!(
        peak_of(&l) > 0.01,
        "the throw must survive the flip, not be cut: {}",
        peak_of(&l)
    );
    assert!(steps < 0.5, "and it must not click: the largest step was {steps}");
}

#[test]
fn two_inserts_chain_in_column_order() {
    // Slot 1 then slot 2, the band's left-to-right order: a drive before a crush is not the same sound as a crush before a drive.
    // …render both orders (the same two kinds, swapped) and assert the blocks differ…
}
```

- [ ] **Step 2: Run them to fail** — the tail test hears the old path cut (the engine is cleared today by nothing, so the repeats are
  returned as a send, not mixed into the channel, and the flip's output steps); the chain test compares two identical blocks.

- [ ] **Step 3: Implement** the routing-change handling: each strip slot's engine is fed **the tap** in `Send` and **the channel** in
  `Insert`, and the input **walks** between the two levels as the gain walks — the tap is the same signal scaled by the mute and, at
  `POST`, the fader, so a step there would be audible on an instantaneous wet (found in review; a step was 1.8× the material's own
  step on a drive). Its **output** is taken `1 - gain` to the master return and `gain` into the
  channel (the insert's mix), where one `Smooth` per slot — `routing_gain`, walking to 1 for `Insert` and 0 for `Send` over the mute's ramp
  — drives the pair. Never clear the engine on a routing change: a *kind* change clears in `reconcile`. Snap the gain when it is within a
  sample of its target, like the mute does, so a settled slot costs no extra arithmetic.

- [ ] **Step 4: Gates.**

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(mixer): a routing change cross-fades, and the insert order is the band's"
```

---

### Task 4: The face — the card's key, the heading's marker, the knob's words

**Why this is one task.** The three surfaces say one thing between them: *what a slot is* (the card), *that it is inserted* (the heading),
and *what its send knob now means* (the tip). A face that tells two of the three lies at the third.

**Files:**
- Modify: `rust/crates/acid-app/src/ui/effect_picker.rs` (the routing key, the card's height)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (the heading's second line, the send cells' detail)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (`Control::Routing`, and the send tips' computed line)
- Test: `tests/mixer_live.rs`

**Interfaces:**

```rust
// acid_app::ui::tips
Control::Routing        // title "ROUTING", what "…"; the card's key

// acid_app::ui::effect_picker
// `picker_rows` gains `routing: Option<Rect>` — `None` on a `GLOBAL` target, because the rack has no channel.
pub struct PickerRows { pub kinds: Vec<Rect>, pub routing: Option<Rect>, pub close: Rect }
```

- [ ] **Step 1: Write the failing tests** (in `tests/mixer_live.rs`, which owns `upper_band`, `design_screen`, `click_in`, `tip_at`)

```rust
#[test]
fn the_pickers_routing_key_toggles_and_keeps_the_card_up() {
    // A routing is a mode, not an answer: the card stays up so the player watches the row change behind it.
    // …open the card on slot 0 of the track row, click rows.routing.expect("a track row has one"),
    //    assert shared.slots[0].routing() == Insert and panel.effect_picker.is_some()…
}

#[test]
fn the_global_rows_card_offers_no_routing() {
    // The rack's two slots have no channel; the card says so by not offering the key.
    // …open the card on a GLOBAL target, assert picker_rows(...).routing.is_none()…
}

#[test]
fn the_heading_says_when_a_slot_is_inserted() {
    // …set slot 0 inserted, paint a frame, assert the words contain "ACID 1 (INSERT)" and, back at Send, "ACID 1"…
}

#[test]
fn the_send_knob_says_what_it_is_for_its_slot() {
    // …hover TRK1 with slot 0 inserted: the tip says it is the mix; with it sent: it says it is the amount into a fully wet slot…
}

#[test]
fn the_card_still_fits_the_smallest_window() {
    // The card grew a row; the test that pinned its geometry at 0.65x must still hold, routing key inside the card.
}
```

- [ ] **Step 2: Run them to fail** — no `routing` field on `PickerRows`, no tip that says "mix", no `(INSERT)` in the painted words.

- [ ] **Step 3: Implement**

- The card's foot gains a routing key between the kind rows and `CLOSE`: `transport::card_button(ui, "effect-picker-routing", rect,
  routing.label(), lit)` where `lit` and the label come from a **`match` on `Routing`**, written out — never `==`, which is
  `AGENTS.md`'s rule 3. Hovering it is `tips::Control::Routing` with a computed line naming what the key will do. A click writes
  `target.slot(state).set_routing(next)` and leaves `state.effect_picker` set; the card's height grows by one `ROW + GAP`, and `draw`
  re-reads the routing each frame so the key's caption follows the change.
- The heading's second line (the strip's name) gains the marker **for the slot columns only**: `draw_row_heading` is shared with the `EQ`
  column, which is handed the same `&name` and is not routed, so the marker is computed from the column (a `match` on `Column`) and the
  `EQ` heading never prints it. In `Insert` it reads `format!("{name} (INSERT)")`; in `Send`, the name alone.
- The send cells' tip detail: `TRK1`'s and `TRK2`'s computed line depends on their slot's routing — "Inserted: the mix of its first
  slot — left is dry, right is the slot alone" or the send's sentence. `GLB1`/`GLB2` keep the send's, always. The line is what makes
  "the send knob writes the mix" visible; the knob's atomic is the same one either way.
- `Control::Routing` is added to the tips catalogue (one row), so every pointer-landable control still has words, and the F1 card's
  band line in `ui/help.rs` gains the routing key if it fits `HELP_LINE_MAX` (64 chars, and the card's height budget at 0.65× — the
  phase-12 ruling); if it does not fit, the tip is the only place and the plan's Progress says so.

- [ ] **Step 4: Gates**, plus `./docs/guide/check.sh` (the book does not move yet; the check must stay green).

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(panel): the routing is in the card, and the row says so"
```

---

### Task 5: The book, the pictures, the ear and the wishlist

**Files:**
- Modify: `docs/guide/src/25-the-effects.md`, `24-the-mixer.md`, `20-reference.md`, `check.sh`, `src/img/README.md`, `EAR_TESTING.md`,
  `plans/future/wishlist.md`
- Create: the picker card retaken (`docs/guide/src/img/effect-picker.png`), and the band with a track slot inserted
  (`docs/guide/src/img/mixer.png` retaken, or a crop of the inserted row)

- [ ] **Step 1: The routing section** in `25-the-effects.md`: what an insert is (in the channel, after the EQ, before the mute), what it
  costs (the return is folded to mono — a chorus or phaser inserted is not wide, and that is what sends are for), that the send knob is
  the mix when inserted, that the rack's two slots cannot insert, and that a routing change cuts the tail it was holding.
- [ ] **Step 2: The neighbours** — `24-the-mixer.md`'s send section says what `TRK1`/`TRK2` mean when their slot is inserted;
  `20-reference.md`'s card words gain `SEND`/`INSERT` and the heading's marker; `24`'s "what is saved" gains the routing.
- [ ] **Step 3: The pins** in `check.sh`: `INSERT`, `SEND`, the heading marker's shape, the sentence about the mono fold, and a
  `gone_re` for the retired claim (`a slot is always a send` and its phrasing).
- [ ] **Step 4: The pictures** the way `AGENTS.md` says — a fresh `TAKKA_ACID_DATA_DIR`, a display whose `getdisplaygeometry` is
  2000 × 1400 or more, `getwindowgeometry` 1960 × 1340, the pointer parked away. The picker card retaken with its routing key; the band
  with a track slot inserted and its heading marked.
- [ ] **Step 5: The ear** in `EAR_TESTING.md`: an inserted `DRIVE` at mix 1 with the fader down (the dirt alone), the fader riding it,
  mix at the left (the dry, untouched), the mute taking it, and a `CHORUS` inserted sounding narrower than the same chorus sent.
- [ ] **Step 6: The wishlist** — **inserts leave**; **a stereo strip** arrives (what it would move: mute, meter, pan, tap, all four
  sends, and a mono-in engine per send that would have to fold a stereo tap); **a mix knob per slot** leaves, recorded as answered by the
  send knob's second reading.
- [ ] **Step 7: Gates and commit**

```bash
git add -A
git commit -m "docs(guide): the inserts — a slot in the channel, and the send knob as its mix"
```

---

## Progress

- **The design is approved** (`01-inserts-and-the-mix.md`, 2026-12-11). The player picked the mono fold, the send knob as the mix and
  the card as the switch ("Go with your pick"), after a send at maximum left the dry audible under a drive.
- **The builder check** (a fresh subagent, `builder-check-prompt.md`) read the design against the code and raised three questions; all
  three were settled by the author and moved the design, recorded in the design's own *Settled by the builder check*:
  1. **The fader rides the insert**, and the safety net had it backwards: a fader at zero is **silence** (a `PRE` send is the one that
     sounds there), and the engine is fed before the fader so a tail survives a pull. The plan's test now pins the right half.
  2. **`ON` off on an insert is a bypass**, not silence — the mechanical `dry*(1-mix) + wet*mix` with the engine silenced would have muted
     the strip at a mix of 1. Wet gain 0, dry at unity; the test is `an_inserted_slot_that_is_off_is_a_bypass`.
  3. **A routing change blends one engine between two paths** instead of clearing it: its input switches at the block boundary, its output
     moves from the return to the channel over the mute's ramp, so a ringing throw carries on into the channel rather than being cut, and
     there is no hole while a room's pre-delay arrives. The *kind* change still clears, in `reconcile`.
  The check also caught, and the plan now carries: `Routing::Send` must be index 0 and pinned in values (the file's serde default); the
  `(INSERT)` marker is computed per column because `draw_row_heading` is shared with the `EQ`; the routing key needs `tips::Control::Routing`
  and a line in the F1 card if it fits its two budgets; and the routing key uses a `match`, never `==`.
- **All five tasks are built** on `phase-13-inserts`, cut from `main` at `3c33dc8` — phase 11's send tap and phase 12's picker,
  squash-merged as #32 — so this round's PR is based on `main` and is **not** stacked. Each task was committed on its own with all
  gates green (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
  `./docs/guide/check.sh` when the book moved):
  1. `feat(persist): a slot's routing, at SAVE_VERSION 18` — `effects::Routing` (`Send` index 0, `from_index` clamping past the
     catalogue back to `SEND`), `EffectSlot::routing`, `SavedSlot::routing` defaulted, and `sanitize_global_mix` repairing a rack slot
     to `SEND`. Silent by construction: `the_console_still_writes_these_bytes` and the v16 fixture were not touched.
  2. `feat(mixer): a slot in the channel — an insert after the EQ, before the mute` — `routing_path` is the one `match` from routing
     to (on the channel, gain), the insert pre-pass runs the slot's own engine over the post-EQ channel and mixes its mono fold,
     `ON` off is a bypass at unity, and the returns loop skips a slot the pre-pass fed. `tests/no_alloc.rs` gained a thousand-block
     inserted window.
  3. `feat(mixer): a routing change cross-fades, and the insert order is the band's` — `routing_gain` walks per sample and snaps at
     its ends, the `1 - gain` share goes to the return it is leaving, and a slot walking out of `INSERT` keeps its input until the
     gain has finished. The seam between blocks is what the click test measures.
  4. `feat(panel): the routing is in the card, and the row says so` — the card's routing key (a `match` giving caption, light and next
     mode; the card stays up), `headed_name` printing `ACID 1 (INSERT)` on the slot columns only, and the track sends' computed tip
     line.
  5. `docs(guide): the inserts — a slot in the channel, and the send knob as its mix` — `25-the-effects.md`'s routing section,
     `24-the-mixer.md`, `20-reference.md`, `check.sh`'s pins and its two new `gone_re`s, `EAR_TESTING.md`'s ten ear checks, the
     wishlist (inserts and the per-slot mix knob shipped; **the stereo strip** arrived), and both pictures retaken.
- **Deviations, each with its cost**, are recorded here and in the run's Rulings ledger (scratch, and may be gone): this section is
  the record. The three that changed the shape of the work: `Routing::from_index` clamps past the catalogue to `SEND` (the plan's prose
  said "like `EffectKind`", which would have been the last variant; the plan's own test and the design's "a wild routing byte is
  `SEND`" won); no `mix` buffer was added to `StripEffect` in Task 2 (the mixing loop advanced the smoother inline — until the review
  below found the flip needs the per-sample gain after all); and **the F1 card did not gain a routing line**, because a line for it
  made the card 437.97 px tall at 0.65× against 430.30 available — the plan's own fallback, with the key's tip and the guide's routing
  section as where it is said.
- **The branch review** (a fresh reviewer subagent, read-only, over `3c33dc8..7404afd`) found no Critical, two Important and four
  Minor findings. Both Important ones were real and are fixed on the branch with a RED test each:
  1. **An inserted delay that was switched off never reached its own fade-and-clear**, so switching it back on replayed the tail it was
     holding — against the delay's own contract and against a sentence this round had just put in the book. The pre-pass now **runs** a
     bypassed engine while it still holds something and discards its output, so the fade lands and the line empties.
     `an_inserted_delays_off_clears_the_line` was RED (the replay came back at 0.41) and is green. The plan's "runs no engine at all"
     above is corrected in Task 2's step 3.
  2. **The flip's "no click" held only for a delay**, whose wet is old content; a drive's wet is this sample's, so switching the engine's
     input in one step at the block boundary was audible — a seam of `0.13` against material that steps `0.0725`, at `POST` with the
     fader at half. The engine's input now **walks** from the tap's level to the channel's as `routing_gain` walks, so no output crossfade
     is asked to hide an input step; `a_routing_change_on_an_instantaneous_effect_does_not_click` was RED and is green. **This supersedes
     the design's "the input switches at the block boundary"** (builder-check answer 3 above) and **reverses the first "no `mix` buffer"
     ruling**: the walk needs the per-sample gain that the mixing loop also reads, so `StripEffect::mix` is laid out with `input`/`wet_l`/
     `wet_r` at reconcile. The guide's "Changing the routing" paragraph now says the same thing.
  The four Minors: the picker's two `target.global` decisions became one `has_routing`; `25-the-effects.md`'s saved paragraph got its
  "shared" back and was re-wrapped; the book's mute sentence is now scoped to **sends**, because an inserted slot sits before the mute
  and a muted strip keeps filling it (its `check.sh` pin moved with the sentence, and two new pins hold the insert's exception); and the
  sixth — retitling the tip from `ROUTING` to `SEND / INSERT` — was **declined**, because the plan names the title and no other control's
  *title* uses the word (the device card's "routing" is a sentence about ports, not a title).
- **One cosmetic, asked for after the review**: `PRE` and `POST` are one switch drawn twice, and the row gave `PRE` a single send
  cell while `POST` took the rest of the strip — a key and a bar rather than a pair. They are two equal halves now
  (`a_pre_and_post_keys_are_the_same_size` pins the width, the height, the side-by-side order and that both stay inside the strip),
  and `mixer.png` was retaken because the strip's shape moved. Nothing else about the pair changes: one pair for all four sends, one
  click each, the same tips.
