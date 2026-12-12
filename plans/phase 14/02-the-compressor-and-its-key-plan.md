# The Compressor and Its Key — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.
> Steps use `- [ ]` checkboxes.

**Goal:** a seventh effect kind, `COMPRESSOR`, with a **sidechain**: the slot's detector can listen to another track instead of its own
sound, chosen from a card the row's `SC` key opens, at `SAVE_VERSION` 19.

**Architecture:** `acid-core/src/compressor.rs` is feed-forward peak compression with an optional key input; `effects::EffectKind` gains the
kind and `draw_compressor_row` its five controls; `EffectSlot` carries a `sidechain` byte naming the **source's device number** (`0` =
`SELF`), and `persist::SavedSlot` writes it. The mixer keeps a **tap per strip** — the signal it already computes as the dry tap — in a
double-buffered set of key buffers, so a sidechained slot's engine reads the source's previous block, one block old for every source. A
compressor with no key uses its own input; `SELF`, a removed source and a non-compressor all hand the engine an empty slice.

**Tech Stack:** Rust 2024, `acid-core` (DSP), `acid-app` (egui 0.37 / eframe, cpal, midir, serde), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 14/01-the-compressor-and-its-key.md` — read it first. Its approach table is the record of the player's calls, and
its "What is left to the builder" decides what this plan leaves open.

**Base:** `phase-14-compressor`, cut from `phase-13-inserts` (PR #33, still open). Phase 14 leans on the insert routing, the band's
hover-tips and the picker card's shape, all of which are in that branch. When #33 merges, this branch rebases onto `main`; its PR is
against `main` after that.

## Global Constraints

- **The default console does not move.** The launch slots stay `REVERB`/`DELAY`; `the_console_still_writes_these_bytes` and
  `tests/fixtures/console_default.bin` stay byte-identical, untouched, in every task.
- **`tests/fixtures/session_v16.json` is never regenerated**; the v16 fold is untouched.
- **`SAVE_VERSION` 19.** Every new field `#[serde(default)]`; `tests/persist.rs` pins the bytes and the migration.
- **No allocation, no lock on the audio path.** The key buffers are laid out in `Mixer::new`; a key is a slice of one of them.
  `tests/no_alloc.rs` covers an inserted and a rack-slot sidechained compressor.
- **One catalogue per kind of thing.** `EffectKind` is the kind's list; no positional map beside it; no `_` arm on it; `SEND`/`INSERT`
  is `Routing`, untouched here. The row's key words come from `EffectKind::switches()`.
- **One answer to "is this sidechained":** `EffectSlot::sidechain() != 0`. Not a second switch, not a second field.
- **The source is a device number, never a rack position.** `0` is `SELF`, and `sanitize` floors a device's number at 1 so `0` cannot
  mean two things.
- **One rule for "is this source live":** `state::a_live_source`, shared by the file, the mixer and the removal.
- **Catalogues and tips** (`AGENTS.md`): no font glyphs, a named `egui::Id` for every new control, every pointer-landable control has a
  `tips::Control` entry, every new `pub fn` has a caller.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`,
  plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes the spec implies and no single task's tests would otherwise catch. Each has its test named in the task that owns it.

1. **A compressor that never ducks.** The key is silently empty because the resolution, the double buffer or the `numbers` list disagree.
   Owned by Task 4: `a_keyed_compressor_ducks_when_the_key_plays` and `the_latency_is_one_block_whichever_way_the_strips_are_ordered`.
2. **A key that ignores its source's fader or mute.** Owned by Task 4: `the_key_follows_its_sources_fader` and
   `the_key_stops_with_its_sources_mute`.
3. **A file that silently turns a compressor into a ducker.** `0` vs a number, a removed source, a self-reference, a device numbered `0`.
   Owned by Task 3: the four repair tests beside `the_save_version_is_pinned_at_nineteen`.
4. **A live removal leaving a ghost light.** Owned by Task 5: `removing_the_keying_track_unkeys_the_compressor`.
5. **The card at 0.65× with four tracks, and its place in the Escape order.** Owned by Task 5:
   `the_sidechain_card_fits_the_smallest_window` and `the_sidechain_card_closes_on_escape_first`.
6. **The console's bytes under a compressor.** The kind is in the picker, not in the two launch slots. Owned by Tasks 2 and 4 through
   the existing fixture test.

---

### Task 1: The engine — compression, and a detector that can listen elsewhere

**Why this is one task.** The curve, the detector and the key are one function's arithmetic; half of them is a compressor that measures the
wrong thing. No wiring is in this task, so a broken curve cannot be blamed on the mixer.

**Files:**
- Create: `rust/crates/acid-core/src/compressor.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (`pub mod compressor;`)
- Test: `rust/crates/acid-core/tests/compressor.rs`

**Interfaces:**

```rust
// acid_core::compressor
pub struct Compressor { /* … */ }
impl Compressor {
    pub fn new(sample_rate: f32) -> Self;
    /// `thresh`, `ratio` and `release` are the slot's three knobs, `0…1`; `fast` is the attack's key.
    pub fn set(&mut self, on: bool, thresh: f32, ratio: f32, release: f32, fast: bool);
    /// Mono in, stereo out, 100 % wet. `key` empty means "the input is the detector's signal"; otherwise the key is, per sample.
    /// The three slices are read to the shortest of them.
    pub fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32]);
    pub fn is_silent(&self) -> bool;
    pub fn clear(&mut self);
    /// The gain the last sample was multiplied by: 1.0 untouched, less while it compresses. For tests, and nothing else reads it.
    pub fn gain(&self) -> f32;
}
```

- [ ] **Step 1: Write the failing tests** in `acid-core/tests/compressor.rs`, with a `RATE` const of `48_000.0`, a `tone(level)` helper
      that fills a block with a sine, and `block(&mut Compressor, input, key) -> Vec<f32>` returning the left side:

```rust
#[test]
fn below_the_threshold_it_is_a_wire() {
    // `THRESH` at the right is 0 dBFS: nothing a 0.25 tone does can reach it.
    let mut c = compressor(1.0, 0.5, 0.5, false);   // thresh knob at 1.0 = no compression
    assert!((c.gain() - 1.0).abs() < 1e-6);
    let out = block(&mut c, &tone(0.25), &[]);
    assert!((peak(&out) - 0.25).abs() < 1e-3, "{}", peak(&out));
}

#[test]
fn above_the_threshold_it_falls_by_the_ratio() {
    // `RATIO` at the middle is about 4.5:1; a tone well above the threshold comes out quieter than it went in.
    let mut c = compressor(0.6, 0.5, 0.2, false);
    let out = block_charged(&mut c, &tone(0.6));
    assert!(peak(&out) < 0.6 * 0.75, "{}", peak(&out));
    assert!(peak(&out) > 0.6 * 0.05, "it compresses, it does not mute: {}", peak(&out));
}

#[test]
fn a_slow_release_recovers_later_than_a_fast_one() {
    // A loud block, then a quiet one: the gain must climb back more slowly at the release's left.
    let slow = recovery(0.05);
    let fast = recovery(0.95);
    assert!(slow < fast, "slow {slow} fast {fast}");
}

#[test]
fn fast_attack_catches_what_slow_lets_through() {
    // The first sample of a burst: a 5 ms attack has already moved, a 35 ms one has not.
    let fast = first_sample_gain(true);
    let slow = first_sample_gain(false);
    assert!(fast < slow, "fast {fast} slow {slow}");
}

#[test]
fn the_key_ducks_an_input_the_detector_never_hears() {
    // The signal is quiet enough not to trigger anything; the key is loud. With the key the output is quieter than without it —
    // the sidechain is a real second input and not a label.
    let input = tone(0.20);
    let mut self_keyed = compressor(0.6, 0.6, 0.2, false);
    let mut side_keyed = compressor(0.6, 0.6, 0.2, false);
    let plain = block_charged(&mut self_keyed, &input);
    let ducked = block_charged_with_key(&mut side_keyed, &input, &tone(0.9));
    assert!(peak(&ducked) < peak(&plain) * 0.9, "{} against {}", peak(&ducked), peak(&plain));
}

#[test]
fn clear_forgets_the_detector() {
    let mut c = compressor(0.5, 0.8, 0.2, false);
    block_charged(&mut c, &tone(0.9));
    c.clear();
    assert!((c.gain() - 1.0).abs() < 1e-6);
}

#[test]
fn every_knob_at_its_ends_is_finite() {
    for thresh in [0.0, 1.0] {
        for ratio in [0.0, 1.0] {
            for release in [0.0, 1.0] {
                let mut c = compressor(thresh, ratio, release, true);
                let out = block_charged(&mut c, &tone(1.0));
                assert!(out.iter().all(|s| s.is_finite()), "{thresh} {ratio} {release}");
            }
        }
    }
}
```

- [ ] **Step 2: Run them to fail** — `cargo test -p acid-core --test compressor` cannot find the module.

- [ ] **Step 3: Implement** `acid_core::compressor` — the shape of `shaper.rs`: a `new` that lays nothing out, a `set` that records the
      coefficients and clears when `on` goes false, one `process` loop, `is_silent`/`clear` by the `quiet`/`SILENT_RUN` idiom on the
      input, and the values the spec pins:

  | Knob | Range |
  |---|---|
  | `THRESH` | knob 0…1 → 0 dBFS at the left … −48 dBFS at the right (right compresses more) |
  | `RATIO` | knob 0…1 → 1:1 … 20:1, logarithmically |
  | `RELEASE` | knob 0…1 → 30 ms … 1 s, logarithmically |
  | attack | `FAST` 5 ms, `SLOW` 35 ms |

  The detector is a peak follower (`env += coeff * (|signal| - env)`, the attack's coefficient while rising and the release's while
  falling); the gain is `10^(gain_db/20)` with `gain_db = -(1 - 1/ratio) * max(0, level_db - threshold_db)`; no makeup.

- [ ] **Step 4: Run the tests to pass** — `cargo test -p acid-core --test compressor`.

- [ ] **Step 5: Gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
git add -A && git commit -m "feat(core): a compressor, and a detector that can listen to a key"
```

---

### Task 2: The seventh kind, and its row

**Why this is one task.** The catalogue and the row are one face: a kind with no row is unpickable and unplayable, and a row with no kind
has nothing to draw.

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs` (`Compressor`)
- Modify: `rust/crates/acid-app/src/state.rs` (`EffectSlot::sidechain`/`set_sidechain`: the byte the row's light reads)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (`draw_slot_row`'s arm, `draw_compressor_row`, the delay row's words from the
  catalogue)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (`MixCompAttack`, `MixCompSidechain`)
- Test: `src/effects.rs` module tests, `src/state.rs` module tests, `tests/mixer_live.rs`

**Interfaces:**

```rust
// acid_app::state
impl EffectSlot {
    pub fn sidechain(&self) -> usize;            // 0 = SELF, otherwise a device number
    pub fn set_sidechain(&self, source: usize);
}

// acid_app::effects
pub enum EffectKind { …, Compressor }            // appended, index 6
// Compressor: label "COMPRESSOR"; knobs ["THRESH", "RATIO", "RELEASE"];
// switches [Some(KindSwitch { on: "FAST", off: "SLOW" }), None];
// launch [0.55, 0.5, 0.45]; says() one ASCII sentence naming the knobs and the two keys.

// acid_app::ui::tips
Control::MixCompAttack        // the row's FAST/SLOW key
Control::MixCompSidechain     // the row's SC key

// acid_app::ui::mixer_panel
fn draw_compressor_row(
    ui: &mut egui::Ui, state: &mut PanelState, rects: &ColumnRects,
    effect: &crate::state::EffectSlot, slot: usize, row: Row, control: tips::Control,
    scale: f32, palette: Palette,
)
```

- [ ] **Step 1: Write the failing tests**

In `src/effects.rs`'s tests, extend `the_finished_catalogue_is_pinned_in_order`:

```rust
assert_eq!(EffectKind::Compressor.index(), 6);
assert_eq!(EffectKind::Compressor.knobs(), ["THRESH", "RATIO", "RELEASE"]);
assert_eq!(
    EffectKind::Compressor.switches(),
    [Some(KindSwitch { on: "FAST", off: "SLOW" }), None],
    "the SC key is a door, not a switch: the sidechain's source is the slot's byte"
);
```

and add to the pinned array `EffectKind::Compressor` as its seventh element.

In `tests/mixer_live.rs`:

```rust
#[test]
fn the_compressor_row_draws_its_knobs_and_its_keys() {
    // The seven knobs' captions and the two keys at the foot of the heading, on both rows.
    // …set slots[0] and global.slots[0] to Compressor, paint a frame, assert the words contain
    //   "THRESH" "RATIO" "RELEASE" (twice each) and "SLOW" and "SC"…
}

#[test]
fn the_compressor_keys_write_their_own_slot() {
    // A click on the first column's FAST key sets that slot's switch 0 and nothing else's.
    // …click band.columns[Column::Slot(0).index()][0].extras[0].center(); assert shared.slots[0].switch(0)…
}

#[test]
fn the_picker_offers_the_seventh_kind() {
    // The card's rows come from the catalogue: seven of them, and COMPRESSOR is the last.
    // …picker_rows(…) → kinds.len() == EffectKind::ALL.len() == 7…
}
```

and in `src/state.rs`'s tests:

```rust
#[test]
fn a_fresh_slot_has_no_key() {
    assert_eq!(EffectSlot::new(EffectKind::Compressor).sidechain(), 0);
}
```

- [ ] **Step 2: Run them to fail** — `EffectKind::Compressor` does not exist; seven is six.

- [ ] **Step 3: Implement**

- `effects.rs`: the variant, the `ALL` array type to `[EffectKind; 7]` with `Compressor` last, and its five match arms written out.
- `mixer_panel.rs`: the `draw_slot_row` arm (`EffectKind::Compressor => draw_compressor_row(…)`), the painter (three `knob_cell`s,
  `bool_key` for `ON`, a `bool_key` for the attack reading `EffectKind::Compressor.switches()[0]`, and the `SC` key as a plain
  `ui.interact` + `paint_key` whose lit state is `effect.sidechain() != 0` and whose click does nothing yet — Task 5 gives it the card;
  hover it with `MixCompSidechain` and a computed line naming the source when there is one).
- The delay row's two keys read their words from `EffectKind::Delay.switches()` instead of the literals `"FREE"`/`"SYNC"`/`"PING"`.
- `tips.rs`: two entries, titles `COMP ATTACK` and `COMP SIDECHAIN`.

- [ ] **Step 4: Run the tests to pass** — and the existing delay-row tests must stay green through the catalogue-word tidy:
      `cargo test -p acid-app --test mixer_live`.

- [ ] **Step 5: Gates and commit**

```bash
git add -A && git commit -m "feat(panel): the seventh kind, and the compressor's row"
```

---

### Task 3: The file at 19, and the rule that says what a live source is

**Why this is one task.** The file and the repair rule must agree that a source is a device number or nothing — and the same rule is what
the mixer and the removal will call. Writing it with the file is the only way it cannot drift.

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`a_live_source`, the one rule)
- Modify: `rust/crates/acid-app/src/persist.rs` (`SAVE_VERSION` 19, `SavedSlot::sidechain`, `saved_slot`/`apply_slot`, `sanitize`)
- Test: `tests/persist.rs`

**Interfaces:**

```rust
// acid_app::state
/// The one answer to "is this source still one of ours": a source that names no device in `numbers`, or that is `own`, is 0.
pub fn a_live_source(source: usize, numbers: &[usize], own: Option<usize>) -> usize;

// acid_app::persist
pub struct SavedSlot { pub kind: u8, pub routing: u8, pub sidechain: usize, pub on: bool, … }
pub const SAVE_VERSION: u32 = 19;
```

- [ ] **Step 1: Write the failing tests** in `tests/persist.rs`:

```rust
#[test]
fn a_v18_document_opens_with_every_sidechain_self() {
    // The field is new at 19; a song written at 18 never had one and opens with no key at all.
    // …serialise a default state, set version 18, remove "sidechain" from every slot, write, load, assert 0 everywhere…
}

#[test]
fn a_sidechain_survives_a_round_trip() {
    // A track slot keyed to the second device, the rack's first slot keyed to the first: both come back.
}

#[test]
fn a_sidechain_to_a_missing_device_is_self() {
    // A file whose slot names device 9 in a one-device document is repaired to 0 rather than left pointing at nothing.
}

#[test]
fn a_track_never_keys_itself() {
    // Slot 0 of device 1 naming device 1 is 0: "self" has one spelling, and SELF is the compressor's own sound.
}

#[test]
fn a_device_numbered_zero_is_repaired_so_zero_is_only_self() {
    // A hand-edited document numbering a device 0 is floored to a positive number: 0 can never name a device.
}

#[test]
fn the_save_version_is_pinned_at_nineteen() { /* the existing pin, renamed and moved */ }
```


- [ ] **Step 2: Run them to fail** — `SavedSlot` has no `sidechain`, there is no `a_live_source`, and the pin says 18.

- [ ] **Step 3: Implement**

- `state.rs`: `a_live_source(source, numbers, own)` — `0` when the source names no device in `numbers` or equals `own`.
- `persist.rs`: the field on `SavedSlot` (`#[serde(default)]` type default `0`), written by `saved_slot` and read by `apply_slot`;
  `SAVE_VERSION` 19; `sanitize_devices` floors a device's `number` at 1 **and** de-duplicates as it does today; then, **after** that
  pass, `sanitize` fixes every slot's source through `a_live_source` — each device's two slots with `own = Some(number)` and the rack's
  two with `own = None`, using the document's device numbers.
- Fix the existing `SavedSlot` literals in `tests/persist.rs` and `tests/rack_recall.rs` (add `sidechain`) and the pin's name in the
  version test.

- [ ] **Step 4: Run the tests to pass** — `cargo test -p acid-app --test persist`. `the_console_still_writes_these_bytes` and the v16
      migration tests stay green with their fixtures untouched.

- [ ] **Step 5: Gates and commit**

```bash
git add -A && git commit -m "feat(persist): a slot's sidechain, at SAVE_VERSION 19"
```

---

### Task 4: The key bus — the mixer hands a compressor another strip

**Why this is one task.** The tap, the double buffer, the resolution and the engine's second input are one signal path; any half of them
is a compressor that never ducks.

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Engine::process`, `build_engine`, `Engine::set`, `Mixer::new`, `render`,
  `render_slot`, `render_rack`)
- Modify: `rust/crates/acid-app/src/device.rs` (`BusState::numbers`, `Rack::publish`)
- Test: `tests/mixer.rs`, `tests/no_alloc.rs`, and the `BusState` literals in `src/midi/route.rs` and `src/main.rs`

**Interfaces:**

```rust
// acid_app::audio::mixer (private to the module)
impl Engine {
    fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32]);
}
/// The previous block's taps, and the numbers that name them.
struct Taps<'a> { prev: &'a [Vec<f32>], numbers: &'a [usize] }
impl Taps<'_> {
    /// `own` is the owner's **rack position**; "the strip's own" is compared by **number** (`self.numbers[own]`).
    /// `&[]` for `SELF`, for a source that is gone, and for the strip's own.
    fn key_for(&self, slot: &EffectSlot, own: usize) -> &[f32];
}
fn render_slot(slot: &mut Slot, frame: &mut [f32], left: &mut [f32], right: &mut [f32],
               rack_sends: [&mut [f32]; 2], taps: &Taps, position: usize, key_out: &mut [f32]) -> f32;

// acid_app::device
pub struct BusState { pub slots: Vec<Arc<SharedState>>, pub routes: Vec<InputFilter>,
                      pub global: Arc<GlobalMix>, pub numbers: Vec<usize> }   // derived in `publish`
```

- [ ] **Step 1: Write the failing tests** in `tests/mixer.rs`, with a helper that builds two acid strips, gives one a compressor and
      returns both peaks:

```rust
#[test]
fn a_keyed_compressor_ducks_when_the_key_plays() {
    // Strip 1 has a compressor inserted at a hard setting, keyed to strip 2. With the key, strip 1's peak is lower than with SELF.
}

#[test]
fn the_key_follows_its_sources_fader() {
    // Pulling strip 2's fader to nothing stops the ducking: the key is post-fader.
}

#[test]
fn the_key_stops_with_its_sources_mute() {
    // Muting strip 2 stops it too, even at a fader of 1.
}

#[test]
fn the_keys_insert_is_in_the_key() {
    // Strip 2 with a compressor inserted on it (which lowers it) ducks strip 1 less than the same strip with that insert off.
}

#[test]
fn the_latency_is_one_block_whichever_way_the_strips_are_ordered() {
    // The same two strips in either order: the duck starts on the same block after the key's step, so the delay is the same.
}

#[test]
fn a_removed_source_falls_back_to_the_compressor_itself() {
    // A source number nobody in the rack owns hands the engine `&[]`: the compressor compresses its own strip.
}

#[test]
fn a_rack_slot_can_be_keyed_by_a_track() {
    // A compressor in the rack's first slot, keyed to strip 1, ducks the rack's return.
}

#[test]
fn a_compressor_works_sent_and_inserted() {
    // The same compressor reduces the block in both routings.
}
```

and in `tests/no_alloc.rs`, after the existing compressor-less windows: a window with a sidechained compressor in an insert, and one in a
rack slot, a thousand blocks each, zero allocations.

- [ ] **Step 2: Run them to fail** — `Engine::process` takes three slices, so the tests cannot even set a sidechain.

- [ ] **Step 3: Implement**

- `compressor.rs` is already there (Task 1); `build_engine` gains its arm and `Engine::set` its `set(on, knob0, knob1, knob2, switch0)`
  — the compressor has no second switch.
- `Engine::process` gains `key`; every arm passes it on or ignores it; only `Engine::Compressor` reads it, and only when it is not empty.
- `BusState.numbers`, filled in `Rack::publish` from `devices`; the five `BusState` literals gain the field.
- `Mixer`: `keys: [Vec<f32>; MAX_DEVICES]` and `next_keys: [Vec<f32>; MAX_DEVICES]`, laid out in `new`. In `render`, per block: zero
  `next_keys` (every slot, so a strip that is not rendered taps silence), build `Taps { prev: &self.keys, numbers: &published.numbers }`,
  render every strip to `next_keys[index]`, render the rack, then swap the two arrays.
- `render_slot`: write `key_out[i] = dry` in the per-sample loop; pass `taps.key_for(&slot.state.slots[which], position)` into each
  engine's `process` — the pre-pass and the returns loop, and `render_rack` for the rack's two.
  For a slot that is bypassed (`shut`), the engine still runs (phase 13's rule) on its own input with no key: a bypassed compressor must
  not duck.

- [ ] **Step 4: Run the tests to pass** — plus `the_console_still_writes_these_bytes` unchanged.

- [ ] **Step 5: Gates and commit**

```bash
git add -A && git commit -m "feat(mixer): a strip's output as another slot's key"
```

---

### Task 5: The card, the `SC` key, and the removal that takes the key with it

**Why this is one task.** The card, the key that opens it and the repair that runs when the source goes are one fact's three faces: where
the source is chosen, where it is shown, and what happens when it cannot be shown any more.

**Files:**
- Create: `rust/crates/acid-app/src/ui/sidechain_card.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (`PanelState::sidechain_picker`, `put_cards_away`, the module list, the draw call)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (the `SC` key opens the card; its tip)
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs` (`Escape` order)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (`SidechainSource`)
- Modify: `rust/crates/acid-app/src/device.rs` (`Rack::remove` repairs)
- Test: `tests/mixer_live.rs`, `tests/modal_live.rs`

**Interfaces:**

```rust
// acid_app::ui::sidechain_card
/// The source's candidates in the order the card lists them: `(0, "SELF")` then every other track, by device number and name.
pub fn candidates(panel: &PanelState, target: SlotTarget) -> Vec<(usize, String)>;
pub fn picker_rect(panel: Rect, s: f32, count: usize) -> Rect;
pub struct SidechainRows { pub sources: Vec<Rect>, pub close: Rect }   // one per candidate, in `candidates` order
pub fn picker_rows(area: Rect, s: f32, count: usize) -> SidechainRows;
/// `Some(source)` when a row was picked; the caller writes it. The card closes on a pick, `CLOSE`, `Escape` and a click outside.
#[must_use]
pub fn draw(ui: &mut egui::Ui, state: &mut PanelState, panel: Rect, s: f32) -> Option<usize>;

// acid_app::ui
pub struct PanelState { …, pub sidechain_picker: Option<SlotTarget> }

// acid_app::device
impl Rack { pub fn remove(&mut self, index: usize) -> Result<(), RemoveError>; }  // repairs every slot's source before it returns
```

- [ ] **Step 1: Write the failing tests** in `tests/mixer_live.rs` (which owns `design_screen`, `click_in`, `tip_at`, `painted_text`):

```rust
#[test]
fn the_sc_key_opens_the_sidechain_card() { /* click extras[1] on a compressor row; panel.sidechain_picker == Some(target) */ }

#[test]
fn the_sidechain_card_lists_self_and_the_other_tracks() {
    // Three devices: candidates are SELF, the second and the third by name, never the slot's own strip.
    // A GLOBAL slot's candidates are SELF and every track.
}

#[test]
fn picking_a_track_keys_the_compressor_and_lights_sc() {
    // Click the second row: shared.slots[0].sidechain() == that device's number, the card closes, the row's SC key paints lit,
    // and the session is dirty.
}

#[test]
fn picking_self_unkeys_it() { /* …sidechain() == 0 and the key paints dark… */ }

#[test]
fn the_sidechain_card_closes_on_escape_first() { /* Escape with the card up closes it and leaves the console up */ }

#[test]
fn the_sidechain_card_fits_the_smallest_window() { /* 0.65× with four tracks: the card and every row inside the panel */ }

#[test]
fn removing_the_keying_track_unkeys_the_compressor() {
    // The source goes; the byte is 0 and the SC key paints dark in the next frame.
}
```

and in `tests/modal_live.rs`, `every_open_card()` gains the sidechain card as an eighth entry.

- [ ] **Step 2: Run them to fail** — no module, no field, no repair.

- [ ] **Step 3: Implement**

- `sidechain_card.rs` on the effect picker's pattern (`PADDING`, `ROW`, `GAP`, `TITLE`, its own width), with `candidates` filtering the
  slot's own strip out of a track target and listing every track for a `GLOBAL` one, and the title `SIDECHAIN` over the slot's name.
- The `SC` key (`draw_compressor_row`): click → `state.put_cards_away()` then `state.sidechain_picker = Some(SlotTarget { slot, global: row == Row::Global })`; lit from `effect.sidechain() != 0`; tip `MixCompSidechain` with a computed line naming the source
  ("Keyed from ACID 2.") or saying what a click does.
- `PanelState::put_cards_away` clears the new field; `dispatch::escape`'s **first rung** is `sidechain_picker.take()`, before
  `effect_picker`'s, because it is painted over the band; the draw call sits beside the effect picker's,
  over the same band.
- `Rack::remove`: after taking the device out, run `a_live_source` over every remaining device's two slots (`own = Some(number)`) and the
  rack's two (`own = None`) with the rack's live numbers. `main`'s removal already marks the session dirty; assert it in the test.
- `tips.rs`: `SidechainSource`, title `SIDECHAIN SOURCE`, with the track's name as the card's computed line.

- [ ] **Step 4: Run the tests to pass** — plus the full `modal_live` sweep.

- [ ] **Step 5: Gates and commit**

```bash
git add -A && git commit -m "feat(panel): the sidechain card, its key, and the key a removal takes with it"
```

---

### Task 6: The book, the pictures, the ear and the wishlist

**Files:**
- Modify: `docs/guide/src/25-the-effects.md`, `24-the-mixer.md`, `20-reference.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/README.md`, `EAR_TESTING.md`, `plans/future/wishlist.md`
- Create: `docs/guide/src/img/sidechain-card.png`; retake `docs/guide/src/img/effect-picker.png`

- [ ] **Step 1: `25-the-effects.md`** — `COMPRESSOR` in the kinds table; its own section: the three knobs, `FAST`/`SLOW`, the `SC` key,
  the sidechain card (what it lists, that `SELF` is off), the key being the source's output after its fader and mute and one block old,
  and that there is no makeup because the fader is it. A sentence on the chain of two inserts if the section needs it.
- [ ] **Step 2: `24-the-mixer.md`** — the sends' page already says a slot can be inserted; add the key's one line where it describes what a
  slot is, and add "its key" to the saved fields. `20-reference.md`: the card's words (`SIDECHAIN`, `SELF`, the tracks, `CLOSE`), the
  row's two keys, the gesture "click `SC`: the sidechain list", and `COMPRESSOR` in the kinds list.
- [ ] **Step 3: The pins** in `check.sh`: `COMPRESSOR`, `THRESH`, `RATIO`, `RELEASE`, `SIDECHAIN`, `SELF`, `FAST`, `SLOW`, the key's
  sentence, and a `gone_re` for the retired count ("six kinds" / "six effects").
- [ ] **Step 4: The pictures** the way `AGENTS.md` says — a fresh `TAKKA_ACID_DATA_DIR`, a display whose `getdisplaygeometry` is 2000 ×
  1400 or more, `getwindowgeometry` 1960 × 1340, the pointer parked away. Retake the picker (seven rows) and take the sidechain card.
  A `-crop` of the compressor's row may be taken from the same state. Record both in `img/README.md`.
- [ ] **Step 5: The ear** in `EAR_TESTING.md`: a kick ducking the bass by the fader, the mute stopping it, `SELF` for a squash, a fast
  release that breathes.
- [ ] **Step 6: The wishlist** — record the round; add the compressor's leftovers (a makeup knob, a knee, a lookahead, a filtered key) as
  one entry.
- [ ] **Step 7: Gates and commit**

```bash
./docs/guide/check.sh
git add -A && git commit -m "docs(guide): the compressor and its key"
```

---

## Progress

- **The design is approved** (`01-the-compressor-and-its-key.md`, 2026-12-12). The player asked for a compressor with a sidechain, chose
  the cross-strip key, then the `SC` key's own card listing the tracks, with `SELF` = off and the effects picker kept kinds-only. A
  builder check read the design against the code and raised three questions; two were settled in the design (the byte is the only truth;
  a device number is floored at 1) and the third — a source removed mid-session — the player ruled on: clear it at removal.
- **All six tasks are built**, one commit each, and the branch's review has been answered. The branch is `phase-14-compressor`, cut from
  `phase-13-inserts` (PR #33, open), so it is stacked on the inserts round and rebases onto `main` when that merges. Per task, the
  commit that carries it and the tests that prove it:
  - Task 1 `a5d2082` — `acid-core/src/compressor.rs` and its eight tests.
  - Task 2 `c6cb1ed` — `EffectKind::Compressor`, `EffectSlot::sidechain`, the row and its three tests.
  - Task 3 `5cc6a9d` — `SavedSlot::sidechain` at `SAVE_VERSION` 19, `state::a_live_source`, five persist tests.
  - Task 4 `2c57948` — `BusState::numbers`, the `Taps` double buffer, seven mixer tests and the keyed `no_alloc` windows.
  - Task 5 `1154526` — `ui/sidechain_card.rs`, the `SC` door, `Rack::remove`'s repair, six panel tests and the modal sweep's eighth card.
  - Task 6 `e5f777e` — the book, `check.sh`'s pins, both pictures, `EAR_TESTING.md` and the wishlist.
- **The branch review** (a fresh read-only subagent over `git diff phase-13-inserts..HEAD`) found no Critical, three Important and nine
  Minor; all are settled in this branch. What it found and what was done:
  - **I1 — the guide's key latency was wrong by an order of magnitude** ("under a millisecond"; one buffer is ~10.7 ms at 512 frames). Both
    `25-the-effects.md` and `EAR_TESTING.md` now say "one audio buffer, around ten milliseconds".
  - **I2 — the `no_alloc` keyed window measured a `CRUSH`**, because the slot's kind was left as the crush from the window above it, and there
    was no rack-slot window at all. The keyed window now sets `Compressor`, and a second thousand-block window keys a **rack** slot.
  - **I3 — `a_removed_source_falls_back_to_the_compressor_itself` compared `SELF` with `SELF`**, because `Rack::remove` had already repaired
    the byte. It now writes a number no device owns after the removal, so the mixer's own resolution is what the first window measures.
  - **M1 — the removal's panel half**: `main` is what applies a `REMOVE` request, so the repair is tested where it can be called (`Rack::remove`)
    and the light's half is a new panel test, `the_sc_light_goes_out_when_the_byte_does`. Cost if this is not enough: no test clicks `REMOVE`
    and watches the byte fall to `SELF` in one frame, because no test can call `main`.
  - **M2 — the live atomics ↔ file link** is now `a_slots_byte_is_what_the_file_carries`, which saves a rack whose slot carries a byte and
    loads it back to the slot the mixer reads.
  - **M3 — positional taps**: a rack whose list changed could hand a keyed slot the machine that used to stand there for one block. `reconcile`
    now clears both tap buffers when the list changes.
  - **M4 — the zeroing was per chunk and the swap per callback.** The zeroing moved out of the chunk loop, so both are once per callback.
  - **M5 — four comments that said something false**: the kind count in `state.rs`, "six letters at most" in `effect_picker.rs` (`COMPRESSOR` is
    ten), and the paint order and Escape order in `ui/mod.rs` and `dispatch.rs`, which now name the sidechain card.
  - **M6 — two book omissions**: `24-the-mixer`'s "What is saved" names the sidechain source, and `20-reference`'s gesture table gains the
    compressor's two keys.
  - **M7 — `compressor.rs`'s module doc miscounted its slices**: the four buffers are stated, and a key shorter than the block is refused rather
    than truncated.
  - **M8 — this section** said "nothing is built"; it is the list above.
  - **M9 — test hygiene**: the duplicate `three_track_panel` call is gone, and the card's row test reads the **painted card** instead of the
    helper that feeds it. The `index() == 6` assertion the reviewer flagged as a restated position is kept: `EffectKind::index` is the save
    file's numbering, and pinning it in values is what rule 4 asks for.
