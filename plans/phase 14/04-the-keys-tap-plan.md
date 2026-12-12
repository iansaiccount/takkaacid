# The Key's Tap — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or superpowers:subagent-driven-development.
> Steps use `- [ ]` checkboxes.

**Goal:** a keyed compressor can listen to its source **before that track's fader** as well as after it, chosen by two keys in the
`SIDECHAIN` card, at `SAVE_VERSION` 20 — so the pump survives the source fader being pulled down.

**Architecture:** `EffectSlot` gains `key_pre: AtomicBool` (`false` = `POST`, today's tap) and `persist::SavedSlot` writes it. The mixer's
key bus grows a **second row per device** — the pre-fader, post-mute signal `render_slot` already computes for a `PRE` send — and
`Taps::key_for` picks the row by the *listening slot's* byte, so two duckers may key one track at different taps. The card writes the
byte and stays open; the `SC` key's tip says which tap it is.

**Tech Stack:** Rust 2024, `acid-core` (DSP), `acid-app` (egui 0.37 / eframe, serde, atomics), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 14/03-the-keys-tap.md` — read it first. Its approach table records why the tap is per-slot, not per-strip, and
`## The one thing that is not obvious` is why the strip publishes two taps.

**Base:** `main` (`c67e3d3`, phase 13 merged) via `phase-14-compressor`, which carries phase 14's compressor and its key. This round is
the next commit on that branch.

## Global Constraints

- **The default console does not move.** `the_console_still_writes_these_bytes` and `tests/fixtures/console_default.bin` stay
  byte-identical; `tests/fixtures/session_v16.json` is never regenerated.
- **`SAVE_VERSION` 20.** The new field is `#[serde(default)]`, so a version-19 document opens with every key on `POST`, which is what it
  did. `tests/persist.rs` pins the bytes and the migration.
- **No allocation, no lock on the audio path.** The pre-fader rows are laid out in `Mixer::new` and cleared the same way the post-fader
  ones are; `tests/no_alloc.rs` gains a pre-fader keyed window.
- **One spelling for one question.** The tap is a `bool` because the console already spells "pre or post" as a bool (`sends_pre`). No
  second enum, no positional list, no `_` arm, no `==` on a catalogue enum.
- **One answer to "which tap does this key use":** `EffectSlot::key_pre()`. The card's light, the tip and the mixer all read that one byte.
- **The source is still a device number**, and `state::a_live_source` is still the one rule for "is this source live". This round does not
  touch either.
- **`SELF` is unaffected.** With no source there is no key slice, so the byte is inert.
- **Catalogues and tips** (`AGENTS.md`): no font glyphs, a named `egui::Id` for every new control, a `tips::Control` entry for the pair,
  every new `pub fn` has a caller.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`,
  plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes this change implies, each with the test that owns it named in the task below.

1. **A key that stops pumping when the fader moves** — the bug this round exists for. Task 2:
   `a_pre_fader_key_keeps_ducking_with_the_source_fader_down`.
2. **A pre-fader key that survives the mute** — the mute must still take everything, or a silent strip keys a detector. Task 2:
   `the_key_still_dies_with_its_sources_mute`.
3. **A strip with two duckers at different taps** — the whole reason the bus has two rows. Task 2: `two_duckers_key_one_track_at_their_own_taps`.
4. **An old document turning into a ducking one** — a v19 file must open on `POST`. Task 1:
   `a_v19_document_opens_with_every_key_post`.
5. **A card that closes when a tap is picked**, or a light that reads something other than the byte. Task 3:
   `the_card_writes_the_key_tap_and_stays_open`, `the_pre_key_is_lit_from_the_byte`.

---

### Task 1: The byte, and the file at 20

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`EffectSlot`, ~line 34)
- Modify: `rust/crates/acid-app/src/persist.rs` (`SavedSlot` ~163, `saved_slot` ~843, `apply_slot` ~856, `SAVE_VERSION` ~486)
- Test: `rust/crates/acid-app/src/state.rs` (its `mod tests`, beside `a_fresh_slot_has_no_key`)
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/rack_recall.rs` (`SavedSlot` literals)

**Interfaces:**
- Consumes: nothing (first task).
- Produces: `EffectSlot::key_pre(&self) -> bool`, `EffectSlot::set_key_pre(&self, pre: bool)`; `SavedSlot::key_pre: bool`;
  `persist::SAVE_VERSION == 20`.

- [ ] **Step 1: Write the failing tests**

In `state.rs`'s test module, beside `a_fresh_slot_has_no_key`:

```rust
#[test]
fn a_fresh_slot_keys_post_fader() {
    let slot = EffectSlot::default();
    assert!(!slot.key_pre(), "a fresh key listens after the source fader");
    slot.set_key_pre(true);
    assert!(slot.key_pre());
}
```

In `tests/persist.rs`, beside the sidechain tests:

```rust
#[test]
fn a_v19_document_opens_with_every_key_post() {
    // Version 19 had one tap: post-fader. An absent field has to mean that, or every saved song becomes a ducking one.
    let mut document = serde_json::to_value(&devices(&[1, 2])).expect("a document");
    document["version"] = serde_json::json!(19);
    document["devices"][0]["mix"]["slots"][0]
        .as_object_mut()
        .expect("a slot")
        .remove("key_pre");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), serde_json::to_vec(&document).unwrap()).unwrap();
    let opened = load_or_default(dir.path());
    assert!(!opened.devices[0].mix.slots[0].key_pre, "post-fader");
}

#[test]
fn a_key_tap_survives_a_round_trip() {
    let mut state = devices(&[1, 2]);
    state.devices[0].mix.slots[0].key_pre = true;
    let dir = tempfile::tempdir().unwrap();
    save(dir.path(), &state).unwrap();
    let opened = load_or_default(dir.path());
    assert!(opened.devices[0].mix.slots[0].key_pre);
    assert!(!opened.devices[0].mix.slots[1].key_pre, "and the other slot is untouched");
}
```

Rename the version pin: `the_save_version_is_pinned_at_nineteen` → `the_save_version_is_pinned_at_twenty`, asserting `20`.

- [ ] **Step 2: Run them and watch them fail**

Run: `cd rust && cargo test -p acid-app --test persist a_v19_document_opens_with_every_key_post`
Expected: FAIL to compile — `no field key_pre`.

- [ ] **Step 3: Implement**

- `state.rs`: `EffectSlot` gains `key_pre: AtomicBool`, initialised `AtomicBool::new(false)` where `sidechain` is initialised, plus
  `pub fn key_pre(&self) -> bool { self.key_pre.load(Ordering::Relaxed) }` and
  `pub fn set_key_pre(&self, pre: bool) { self.key_pre.store(pre, Ordering::Relaxed) }`. Doc comment: `false` is `POST` — the tap the
  round before this one shipped — and `true` is the source **before its fader, after its mute**.
- `persist.rs`: `SavedSlot` gains `key_pre: bool` after `sidechain`, with a doc line saying `false` is `POST` and that it is inside the
  struct's existing `#[serde(default)]`. `saved_slot` writes `key_pre: slot.key_pre()`; `apply_slot` calls `slot.set_key_pre(saved.key_pre)`.
  `SAVE_VERSION` becomes `20`, and its doc comment says what 20 is.
- Every `SavedSlot { … }` literal in `tests/persist.rs` and `tests/rack_recall.rs` gains `key_pre: false`.

- [ ] **Step 4: Run the tests and make them pass**

Run: `cd rust && cargo test -p acid-app --test persist && cargo test -p acid-app --lib state`
Expected: PASS, and the version pin reads twenty.

- [ ] **Step 5: Gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
cd .. && ./docs/guide/check.sh
git add -A && git commit -m "feat(persist): a slot's key tap, at SAVE_VERSION 20"
```

---

### Task 2: The strip publishes two taps

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Taps` ~349, `Mixer` ~600, `new` ~700, `render` ~900, `reconcile` ~1093,
  `render_slot` ~387, `render_rack` ~800)
- Test: `rust/crates/acid-app/tests/mixer.rs`, `rust/crates/acid-app/tests/no_alloc.rs`

**Interfaces:**
- Consumes: `EffectSlot::key_pre()`, `EffectSlot::set_key_pre(bool)` from Task 1.
- Produces: `struct Taps<'a> { prev_post: &'a [Vec<f32>], prev_pre: &'a [Vec<f32>], numbers: &'a [usize] }` with
  `fn key_for(&self, slot: &EffectSlot, own: Option<usize>) -> &[f32]`; `Mixer` fields `keys`/`next_keys` (post) and
  `keys_pre`/`next_keys_pre` (pre); `render_slot`'s `key_out: (&mut [f32], &mut [f32])`.

- [ ] **Step 1: Write the failing tests**

In `tests/mixer.rs`, beside the keyed-ducking tests, using the file's existing `ducked_peak` fixture and adding a `source_fader` field to
its `Ducking` struct (default `1.0`, written with `state.volume.set(…)`):

```rust
#[test]
fn a_pre_fader_key_keeps_ducking_with_the_source_fader_down() {
    // The bug the round exists for: a kick pulled down under the mix must still duck a bass keyed to it before its fader.
    let down_and_pre = ducked_peak(Ducking { source_fader: 0.0, key_pre: true, ..Ducking::default() }, 16);
    let down_and_post = ducked_peak(Ducking { source_fader: 0.0, ..Ducking::default() }, 16);
    let up = ducked_peak(Ducking::default(), 16);
    assert!(down_and_pre < up * 0.9, "a pre-fader key ducks {down_and_pre} against {up} at full fader");
    assert!((down_and_post - up / 64.0).abs() < up / 64.0, "a post-fader key at zero fader ducks nothing: {down_and_post}");
}

#[test]
fn the_key_still_dies_with_its_sources_mute() {
    // `PRE` on this console is before the fader and **after** the mute: a muted strip is nothing, in a send and in a key.
    let muted_pre = ducked_peak(Ducking { source_muted: true, key_pre: true, ..Ducking::default() }, 16);
    let up = ducked_peak(Ducking::default(), 16);
    assert!((muted_pre - up / 64.0).abs() < up / 64.0, "a muted key ducks nothing: {muted_pre}");
}

#[test]
fn two_duckers_key_one_track_at_their_own_taps() {
    // Two listeners on one source, one keyed pre-fader and one post, in the same render pass: both read the same device's row and take
    // different taps of it, which is why the bus carries two. The source's fader is at zero, so only the pre-fader listener can duck.
    let (pre_peak, post_peak) = two_listener_peaks();
    let unkeyed = ducked_peak(Ducking { keyed: false, ..Ducking::default() }, 16);
    assert!(pre_peak < unkeyed * 0.9, "the pre-fader listener ducks: {pre_peak} against {unkeyed}");
    assert!(
        (post_peak - unkeyed).abs() < unkeyed * 0.1,
        "the post-fader listener hears nothing to duck: {post_peak} against {unkeyed}"
    );
}
```

`two_listener_peaks() -> (f32, f32)` is a local helper in the same file: `rack_of(3)`, the source at `volume.set(0.0)`, devices 0 and 2
both a `Compressor` in slot 0 with `THRESH` 0.9 and `RATIO` 1.0, device 0 `set_key_pre(true)` and device 2 `set_key_pre(false)` — then
sixteen blocks of the same `Mixer` the fixture builds, returning `(device 0's peak, device 2's peak)` from their `state.peak` cells. The
`Ducking` struct also gains `keyed: bool` (default `true`), so an unkeyed reference is one field rather than a second fixture.

In `tests/no_alloc.rs`, after the keyed window: the same slot with `set_key_pre(true)`, a thousand blocks, zero allocations.

- [ ] **Step 2: Run them and watch them fail**

Run: `cd rust && cargo test -p acid-app --test mixer a_pre_fader_key_keeps_ducking`
Expected: FAIL to compile — no field `key_pre` on `Ducking`, no method `set_key_pre` reachable from the mixer's view. Then, once it
compiles, FAIL on the assertion: the pre-fader key ducks nothing at a zero fader.

- [ ] **Step 3: Implement**

- `Mixer`: `keys_pre`/`next_keys_pre: Vec<Vec<f32>>`, allocated beside `keys`/`next_keys` in `new` with the same `max_block`
  (`(0..MAX_DEVICES).map(|_| vec![0.0; max_block]).collect()`), zeroed beside them once per callback, `std::mem::swap` + re-store beside
  them at the end of `render`, and cleared beside them in `reconcile`'s list-changed branch.
- `Taps`: replace `prev` with `prev_post`/`prev_pre`; `key_for` resolves the number to a position as it does now, then answers
  `if slot.key_pre() { &self.prev_pre[position] } else { &self.prev_post[position] }`.
- `render_slot`: `key_out` becomes `(&mut [f32], &mut [f32])`, and the loop writes both — `post[i] = dry; pre[i] = pre * fade;` — with a
  comment saying the two taps are the strip *and* the same strip before its fader, post-mute, pre-pan.
- `render` and `render_rack` pass `(&mut next_keys[i], &mut next_keys_pre[i])`.

- [ ] **Step 4: Run the tests and make them pass**

Run: `cd rust && cargo test -p acid-app --test mixer && cargo test -p acid-app --test no_alloc`
Expected: PASS.

- [ ] **Step 5: Gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
cd .. && ./docs/guide/check.sh
git add -A && git commit -m "feat(mixer): a key from either side of the source's fader"
```

---

### Task 3: The card's two keys

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sidechain_card.rs` (`picker_rows`, `draw`)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (one entry, beside `SidechainSource`)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (`draw_compressor_row`'s `keyed_by` tip)
- Test: `rust/crates/acid-app/tests/mixer_live.rs`

**Interfaces:**
- Consumes: `EffectSlot::key_pre()`/`set_key_pre(bool)`.
- Produces: `SidechainRows { sources, pre, post, close }` — `picker_rows`'s return grows two `Rect`s — and
  `tips::Control::SidechainTap`.

- [ ] **Step 1: Write the failing tests**

In `tests/mixer_live.rs`, beside the other card tests:

```rust
#[test]
fn the_card_writes_the_key_tap_and_stays_open() {
    // A tap is a mode, not an answer: the picker's `SEND`/`INSERT` precedent — the key writes, the card stays up, the light follows.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    panel.sidechain_picker = Some(ui::SlotTarget { slot: 0, global: false });
    let rows = ui::sidechain_card::picker_rows(
        ui::sidechain_card::picker_rect(upper_band(), 1.0, 3),
        1.0,
        3,
    );
    common::click_in(&ctx, design_screen(), &mut panel, &shared, rows.pre.center(), Modifiers::NONE);
    assert!(shared.slots[0].key_pre(), "`PRE` writes the byte");
    assert!(panel.sidechain_picker.is_some(), "and the card stays open");
    assert!(panel.dirty);
}

#[test]
fn the_pre_key_is_lit_from_the_byte() {
    // The light is a reading of the byte, so it follows a write and a load without a second field.
    let ctx = Context::default();
    let (mut panel, shared) = three_track_panel(EffectKind::Compressor);
    shared.slots[0].set_key_pre(true);
    panel.sidechain_picker = Some(ui::SlotTarget { slot: 0, global: false });
    let words = painted_text(&run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]));
    let card: Vec<&String> = words.iter().skip_while(|word| *word != "SIDECHAIN").collect();
    assert!(card.iter().any(|word| **word == "PRE"), "{card:?}");
    assert!(card.iter().any(|word| **word == "POST"), "{card:?}");
}
```

And in `the_sc_key_opens_the_sidechain_card`'s file, a check that the card's rows still fit at 0.65× with the two keys:
extend `the_sidechain_card_fits_the_smallest_window` to assert `card.contains_rect(rows.pre)`, `rows.post` and `rows.close`, and that
`rows.pre`/`rows.post` do not overlap each other or `close`.

And the row's tip must say which tap it is — extend `picking_a_track_keys_the_compressor_and_lights_sc` with the pre-fader half:

```rust
shared.slots[0].set_key_pre(true);
let pre_tip = tip_at(&ctx, &mut panel, &shared, sc);
assert!(pre_tip.contains("pre-fader"), "the row's tip names the tap: {pre_tip:?}");
```

- [ ] **Step 2: Run them and watch them fail**

Run: `cd rust && cargo test -p acid-app --test mixer_live the_card_writes_the_key_tap`
Expected: FAIL to compile — `SidechainRows` has no field `pre`.

- [ ] **Step 3: Implement**

- `sidechain_card`: `SidechainRows` gains `pre`/`post`. `picker_rows` splits the bottom row `CLOSE` already occupies: `pre` at the left
  edge of the content column, `post` immediately right of it (equal halves of a `CLOSE`-wide block, the phase-13 cosmetic's shape), and
  `CLOSE` where it is. `draw` paints them with `transport::card_button` under ids `("sidechain-pre")`/`("sidechain-post")`, lit from
  `current_key_pre = target.slot(state).map(|slot| slot.key_pre())`, and a click writes through `slot.set_key_pre(true|false)`, sets
  `state.dirty`, and **does not** clear `state.sidechain_picker`. Hover both with `tips::Control::SidechainTap`.
- `tips.rs`: `SidechainTap => Tip { title: "KEY TAP", what: "Where the key is taken from the track you picked. POST is after that track's fader, so pulling the fader down lets the duck go; PRE is before it, so the pump stays with the fader down. Either way the mute takes it away.", shortcut: None }`.
- `mixer_panel::draw_compressor_row`: `keyed_by` becomes `Keyed from ACID 2, pre-fader.` when the byte says pre (and stays
  `Keyed from ACID 2.` when post), so the row's tip agrees with the card.

- [ ] **Step 4: Run the tests and make them pass**

Run: `cd rust && cargo test -p acid-app --test mixer_live && cargo test -p acid-app --test modal_live`
Expected: PASS.

- [ ] **Step 5: Gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
cd .. && ./docs/guide/check.sh
git add -A && git commit -m "feat(panel): the key's tap, and the two keys that ask for it"
```

---

### Task 4: The book, the picture, and the plan's own record

**Files:**
- Modify: `docs/guide/src/25-the-effects.md` (`### The key: \`SC\``)
- Modify: `docs/guide/src/20-reference.md` (the mixer gesture table, the card's words)
- Modify: `docs/guide/check.sh` (the fact list)
- Modify: `docs/guide/src/img/sidechain-card.png` and `docs/guide/src/img/README.md`
- Modify: `plans/phase 14/00-phase-14.md` (the round list)

**Interfaces:**
- Consumes: the face from Task 3.
- Produces: nothing code-facing.

- [ ] **Step 1: Write the page**

`25-the-effects.md`'s `SC` section gains a paragraph and a small table:

- the card's bottom row now has `PRE` and `POST` beside `CLOSE`, one switch drawn twice;
- `POST` (lit, the default) is the track **after** its fader — the fader is the key's level, so pulling it down lets the duck go;
- `PRE` (dark) is the track **before** its fader and after its mute — the pump stays with the source fader down;
- the mute takes the key away either way, because `PRE` on this console has never meant before the mute.

`20-reference.md`'s gesture table gains `| click the sidechain card's PRE / POST key | where the key is taken from the track: before its fader, or after it |`, and the card's word list names both.

- [ ] **Step 2: Pin the facts**

`check.sh`'s fact list gains `'PRE' 'POST'` (already there), `'before its fader'`, `'the pump stays with the source fader down'`,
`'one switch drawn twice'`. Then run `./docs/guide/check.sh` and expect `guide: ok`.

- [ ] **Step 3: Retake the card's picture**

The card has two keys it did not have, so the picture contradicts the face. `sidechain-card.png` is retaken exactly as
`img/README.md`'s compressor-round session records (`Xvfb`, the fresh data dir, three tracks, the `TRACK` slot 1 heading at 130,840, the
`COMPRESSOR` row at 980,1018, `SC` at 170,874, the first track's row to give it a source, `SC` again for the lit state, pointer parked at
1990,1390), with `PRE` clicked so the picture shows the tap **chosen** — the row's new keys are the round. The `img/README.md` row is
updated with the new click (`picker_rows`'s `pre` centre, doubled) and the new state.

- [ ] **Step 4: Point the phase's overview at this round**

`plans/phase 14/00-phase-14.md` gains a line under its plan list: `04-the-keys-tap-plan.md` is the follow-up round the player asked for
after playing 02 — the same compressor, with a key that can be taken before the source's fader.

- [ ] **Step 5: Gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
cd .. && ./docs/guide/check.sh
git add -A && git commit -m "docs(guide): a key from before the fader"
```

---

## Progress

- **The design is approved** (`03-the-keys-tap.md`, 2026-12-12): the player asked for a pre-fader key so a ducked track keeps pumping with
  the source fader down; they picked approach **B** — a per-slot byte answered by `PRE`/`POST` keys in the `SIDECHAIN` card — over
  following the strip's send tap, because that would reinterpret songs already saved with `PRE` sends.
- **All four tasks are built**, one commit each, and the branch's review has been answered. Per task, the commit and the tests that prove it:
  - Task 1 `1089edb` — `EffectSlot::key_pre`, `SavedSlot::key_pre`, `SAVE_VERSION` 20. `a_fresh_slot_keys_post_fader`,
    `a_v19_document_opens_with_every_key_post`, `a_key_tap_survives_a_round_trip`, `the_save_version_is_pinned_at_twenty`.
  - Task 2 `d6e0592` — the bus's second tap. `a_pre_fader_key_keeps_ducking_with_the_source_fader_down`,
    `the_key_still_dies_with_its_sources_mute`, `two_duckers_key_one_track_at_their_own_taps`, and a pre-fader window in `no_alloc`.
  - Task 3 `9eeee3d` — the card's `PRE`/`POST` pair. `the_card_writes_the_key_tap_and_stays_open`, `the_pre_key_is_lit_from_the_byte`,
    `the_sidechain_card_fits_the_smallest_window` (extended).
  - Task 4 `f8ea01a` — the book, `check.sh`'s pins, the retaken `sidechain-card.png`, this round in `00-phase-14.md`.
- **The branch review** (a fresh read-only subagent; it could not see the diff or run the gates from its runtime, so it read the tree at HEAD
  and the gates were run here) found no Critical, four Important and six Minor. All settled in the review commit:
  - **The tap's two save-file wires were untested**: `a_slots_byte_is_what_the_file_carries` now sets `key_pre` on a rack slot and asserts it
    through `rack_to_saved`/`saved_to_shared`; dropping the wire in `saved_slot` makes it fail.
  - **`the_pre_key_is_lit_from_the_byte` did not test the light**: both captions are painted whatever `lit` is. It now compares every fill
    painted inside each half across the two byte states; hard-wiring `lit` makes it fail.
  - **This section** said "nothing is built"; it is the list above.
  - **The card's row tip stated the old behaviour** ("taken after that track's fader and mute"), on the card that carries the pair; it now
    says "taken where the pair below the list says".
  - The Minor ones: `SAVE_VERSION`'s doc names what 20 is, the card's own header says a row answers and closes while the pair is a mode, a
    `GLOBAL` row's pair is tested (and it taught the card is one row taller there), `25-the-effects` gives the `PRE` tip and separates the two
    `PRE`/`POST` pairs, `24-the-mixer`'s saved list names the tap, and `EAR_TESTING.md` gains take 12 — the by-ear check of the round itself.
- **The design's own measurements**: the pair's rect is `56 × ROW` at the left of `CLOSE`'s row; the second tap pair is two more
  `MAX_DEVICES`-by-`max_block` buffers, about 32 KB at 48 kHz; a `GLOBAL` card is one row taller than a track's, which is why its rect must
  be asked for with `candidates(...).len()`.
