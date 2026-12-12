# The Picker Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make an effect a *slot* — two per strip, two for the rack, each chosen from a catalogue of six — add the four characters the catalogue was missing (`CHORUS`, `DRIVE`, `PHASER`, `CRUSH`), and give the console `Tab`.

**Architecture:** One catalogue, `effects::EffectKind`, each variant answering its label, its three knob captions, its two switch captions, its launch positions and its one sentence. A slot is `EffectSlot` (kind + on + three positions + two switches) on `SharedState` and on `GlobalMix`; the mixer holds one `EffectEngine` per slot — an enum of the instances — constructed in `reconcile` when a slot's kind changes, and the delay variant takes a line from a pool of eighteen laid out at open. The band becomes three columns: the strip's two slots and the fixed `EQ`. A column's heading opens a picker card that sets that row's kind. The save file moves to 17, reading a version-16 document's bespoke effect fields as legacy fields and folding them onto the two default slots exactly.

**Tech Stack:** Rust 2024, `acid-core` (DSP), `acid-app` (egui 0.37 / eframe, cpal, midir, serde), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 12/01-the-picker.md` — read it first. Values this plan pins (six kinds, three knobs a kind, eighteen lines, `SAVE_VERSION` 17, the exact migration) come from there. Where the plan is silent, the spec's *What is left to the builder* decides. Three deliberate departures from the spec are recorded in `## Progress` with their reasons.

## Global Constraints

- **The default console does not move.** A fresh session's slot 0 is `Reverb` and slot 1 is `Delay` at their current launch positions, so the band and the sound stay what they are — pinned by `the_console_still_writes_these_bytes` against `tests/fixtures/console_default.bin`, which every task leaves byte-identical because no task changes the default mix.
- **The audio path allocates nothing in the render loop.** Eighteen delay lines are laid out in `Mixer::new`; a kind change *constructs* its engine in `reconcile`, which is the path that already allocates, and that exception is named at the site.
- **One catalogue.** `EffectKind::ALL` emits the picker's rows, the band's captions, the file's kind index and the tip's detail line. No `_` arm on it anywhere; no second list beside it; a new variant must fail to compile where a decision is owed.
- **A slot keeps its positions.** A kind change writes the kind index and nothing else: the three knobs and two switches are where the previous kind left them — the `FREE`/`SYNC` idiom, where `TIME` keeps its meaning across a mode the same way.
- **A kind change cuts.** The outgoing engine is `clear()`ed and dropped; a delay's line goes straight back into the pool. No ghost, no fade pool.
- **`SAVE_VERSION` 17.** Every new field `#[serde(default)]`. The old effect fields stay as `#[serde(default, skip_serializing)]` legacy fields the migration reads and nothing writes — fourteen on `Mix` (`verb_send`, `reverb_on`, `reverb_size`, `reverb_damp`, `reverb_predelay`, `delay_send`, `delay_on`, `delay_time`, `delay_free`, `delay_feedback`, `delay_tone`, `delay_pingpong`, `global_send`, `global_delay_send`) and ten on `GlobalMix` (the eight reverb and delay fields plus `delay_free` and `delay_pingpong`).
- **Catalogue rules** (`AGENTS.md`): no font glyphs; an `egui::Id` is named, never numbered; every new control a pointer can land on has a `tips::Control` entry; every new `pub fn` has a caller.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`, plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes the spec implies and no single task's tests would otherwise catch. Each has its test named in the task that owns the code.

1. **A version-16 song after the upgrade.** It must open on the same two effects at the same settings, and the rack sends must survive the fold into an array. Task 1's migration test; Task 9's ear sheet says it too.
2. **A kind change under a ringing tail.** No ghost when a delay becomes something else and later a delay again. Task 1.
3. **The picker's target.** Clicking the rack's row heading must set the rack's slot and not the selected strip's. Task 3.
4. **The pool starving.** Both slots of all four strips plus the rack's two, all delays, is ten live lines; the pool must be eighteen before the picker makes that reachable. Task 2.
5. **The default console still writing its bytes**, and the band still hit-testing at 0.65× after two columns change their captions. Tasks 1 and 3.

---

### Task 1: The slot — one catalogue, one shape, and the migration

**Why this is one task.** The state, the mixer, the file and the band all have to agree that an effect is `kind + on + three positions + two switches`. A commit where two of them disagree is a commit where the console can sound like neither. It is the round's indivisible change, and `the_console_still_writes_these_bytes` is what proves it moved no sample.

**Files:**
- Create: `rust/crates/acid-app/src/effects.rs` (`EffectKind`)
- Modify: `rust/crates/acid-app/src/lib.rs` (`pub mod effects;`)
- Modify: `rust/crates/acid-app/src/state.rs` (`EffectSlot`; `SharedState`'s slots, `sends`, `global_sends`)
- Modify: `rust/crates/acid-app/src/device.rs` (`GlobalMix`'s slots)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`EffectEngine`, `reconcile`, `render_slot`, `render_global_delay`)
- Modify: `rust/crates/acid-app/src/persist.rs` (`SAVE_VERSION` 17, `SavedSlot`, the legacy fields, the migration, `sanitize_effects`)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (`Effect` → the slot columns; the heading from the kind; the strip's four captions)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (the four section tips become the four slot-section tips, and the four send tips' titles move to the face's new words)
- Test: `src/effects.rs` (module tests), `tests/mixer.rs`, `tests/mixer_live.rs`, `tests/persist.rs`

**Interfaces:**

```rust
// acid_app::effects
pub enum EffectKind { Reverb, Delay }            // the four others arrive with their own tasks
impl EffectKind {
    pub const ALL: [EffectKind; 2];
    pub fn index(self) -> usize;
    pub fn from_index(index: u8) -> EffectKind;  // clamps past the end; never panics on a hand-edited file
    pub fn label(self) -> &'static str;          // "REVERB", "DELAY"
    pub fn knobs(self) -> [&'static str; 3];     // the three captions, left to right
    pub fn switches(self) -> [Option<KindSwitch>; 2];
    pub fn launch(self) -> [f32; 3];             // where a fresh slot starts
    pub fn says(self) -> &'static str;           // one sentence for the tip's detail line
}
pub struct KindSwitch { pub on: &'static str, pub off: &'static str }

// acid_app::state
pub struct EffectSlot { /* kind: AtomicU8, on: AtomicBool, knobs: [AtomicF32; 3], switches: [AtomicBool; 2] */ }
impl EffectSlot {
    pub fn new(kind: EffectKind) -> Self;        // off, at the kind's launch positions
    pub fn kind(&self) -> EffectKind;
    pub fn set_kind(&self, kind: EffectKind);    // the index and nothing else
    pub fn is_on(&self) -> bool;
    pub fn set_on(&self, on: bool);
    pub fn knob(&self, index: usize) -> f32;
    pub fn set_knob(&self, index: usize, value: f32);
    pub fn switch(&self, index: usize) -> bool;
    pub fn set_switch(&self, index: usize, value: bool);
}
impl Default for EffectSlot { fn default() -> Self { Self::new(EffectKind::Reverb) } }

// SharedState:  slots: [EffectSlot; 2], sends: [AtomicF32; 2], global_sends: [AtomicF32; 2]
// GlobalMix:   slots: [EffectSlot; 2]
// acid_app::persist::SavedSlot { pub kind: u8, pub on: bool, pub knobs: [f32; 3], pub switches: [bool; 2] }
//   Mix { slots: [SavedSlot; 2], sends: [f32; 2], global_sends: [f32; 2], .. }  (pan, sends_pre, eq_* stay)
//   GlobalMix { slots: [SavedSlot; 2], master, eq_* .. }
```

- Consumes: `acid_core::delay::{Division, position_of, MAX_FEEDBACK}`, `acid_core::param`, and today's `Reverb`, `Delay`, `Eq`.

- [ ] **Step 1: Write the failing tests**

`src/effects.rs`'s own module — the captions are a face fact, so they are pinned; `ALL`'s order is a save-file fact, so it is pinned too:

```rust
#[test]
fn the_catalogue_starts_with_the_two_the_console_had() {
    // The kind is written to the file as its index, so this order is a contract with every song written from here: REVERB is
    // 0 and DELAY is 1, and a kind appended after them cannot move either. The *prefix* is the contract; the finished list is
    // pinned once, in the task that completes the catalogue.
    assert_eq!(&EffectKind::ALL[..2], &[EffectKind::Reverb, EffectKind::Delay]);
    assert_eq!(EffectKind::Reverb.knobs(), ["SIZE", "DAMP", "PRE-DLY"]);
    assert_eq!(EffectKind::Delay.knobs(), ["TIME", "FDBK", "TONE"]);
    assert_eq!(EffectKind::Reverb.switches(), [None, None]);
    assert_eq!(
        EffectKind::Delay.switches(),
        [Some(KindSwitch { on: "FREE", off: "SYNC" }), Some(KindSwitch { on: "PING", off: "PING" })]
    );
    // A hand-edited file may hold any byte: a kind past the end is the last kind, never a panic on the audio path.
    assert_eq!(EffectKind::from_index(200), *EffectKind::ALL.last().unwrap());
}

#[test]
fn every_kind_says_what_its_knobs_do_and_no_two_share_a_caption() {
    let mut seen: Vec<&'static str> = Vec::new();
    for kind in EffectKind::ALL {
        assert_eq!(EffectKind::from_index(kind.index() as u8), kind, "index and ALL must agree");
        assert!(kind.says().len() > 20 && kind.says().is_ascii(), "{} needs a sentence", kind.label());
        for label in kind.knobs() {
            assert!(!label.is_empty() && label.is_ascii());
            assert!(!seen.contains(&label), "{label} appears on two kinds");
            seen.push(label);
        }
        for switch in kind.switches().into_iter().flatten() {
            assert!(switch.on.is_ascii() && switch.off.is_ascii());
        }
    }
}
```

`tests/mixer.rs` — the launch position, and the cut:

```rust
#[test]
fn a_fresh_slot_is_a_reverb_first_and_a_delay_second() {
    let shared = SharedState::new();
    assert_eq!(shared.slots[0].kind(), EffectKind::Reverb);
    assert_eq!(shared.slots[1].kind(), EffectKind::Delay);
    assert!(!shared.slots[0].is_on() && !shared.slots[1].is_on());
    let rack = rack_of(1);
    let global = rack.global_arc();
    assert_eq!(global.slots[0].kind(), EffectKind::Reverb);
    assert_eq!(global.slots[1].kind(), EffectKind::Delay);
}

#[test]
fn a_kind_change_leaves_no_ghost_in_the_line() {
    // A delay ringing, turned to a reverb and back: the line it gets on the way back comes from the pool emptied, so the old
    // throw cannot return. The drop is a cut, the one deliberate cut this console makes.
    let rack = rack_of(1);
    let state = Arc::clone(&rack.devices()[0].state);
    rack.set_transport(Transport::Playing);
    state.slots[1].set_on(true);
    state.sends[1].set(1.0);
    state.slots[1].set_knob(1, 0.9);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) > 0.01, "the throw is ringing first");
    state.slots[1].set_kind(EffectKind::Reverb);
    drop(mixer.render(&mut l, &mut r));
    state.slots[1].set_kind(EffectKind::Delay);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    rack.set_transport(Transport::Stopped);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(peak_of(&l), 0.0, "the old line came back");
}
```

`tests/persist.rs` — the migration, and that nothing writes the old names back:

```rust
/// A version-16 document: the fields a version-16 build wrote, in its own JSON shape. Written here rather than by a helper
/// because the point is what those bytes were, not what this build would produce.
fn a_version_sixteen_document() -> serde_json::Value {
    serde_json::json!({
        "version": 16,
        "devices": [{
            "mix": {
                "pan": 0.0, "verb_send": 0.3, "global_send": 0.2, "verb_pre": false,
                "reverb_on": true, "reverb_size": 0.75, "reverb_damp": 0.25, "reverb_predelay": 0.5,
                "eq_on": false, "eq_low": 0.5, "eq_mid": 0.5, "eq_high": 0.5,
                "delay_send": 0.4, "delay_on": true, "delay_time": 0.25, "delay_free": true,
                "delay_feedback": 0.65, "delay_tone": 0.35, "delay_pingpong": true,
                "global_delay_send": 0.6
            }
        }],
        "global": {
            "master": 0.8,
            "reverb_on": true, "reverb_size": 0.6, "reverb_damp": 0.4, "reverb_predelay": 0.1,
            "eq_on": true, "eq_low": 0.4, "eq_mid": 0.5, "eq_high": 0.6,
            "delay_on": true, "delay_time": 0.5, "delay_free": false,
            "delay_feedback": 0.5, "delay_tone": 0.5, "delay_pingpong": false
        }
    })
}

#[test]
fn a_v16_song_opens_on_the_same_two_effects() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("state.json"), serde_json::to_vec(&a_version_sixteen_document()).unwrap())
        .unwrap();
    let opened = acid_app::persist::load_or_default(dir.path());

    let slot = |kind: EffectKind, on: bool, knobs: [f32; 3], switches: [bool; 2]| SavedSlot { kind: kind.index() as u8, on, knobs, switches };
    let track = &opened.devices[0];
    assert_eq!(track.slots, [slot(EffectKind::Reverb, true, [0.75, 0.25, 0.5], [false, false]),
                             slot(EffectKind::Delay, true, [0.25, 0.65, 0.35], [true, true])]);
    assert_eq!(track.sends, [0.3, 0.4], "the strip's two taps: reverb then delay");
    assert_eq!(track.global_sends, [0.2, 0.6], "and its two sends to the rack, folded out of two scalar names");
    let rack = &opened.global;
    assert_eq!(rack.slots, [slot(EffectKind::Reverb, true, [0.6, 0.4, 0.1], [false, false]),
                            slot(EffectKind::Delay, true, [0.5, 0.5, 0.5], [false, false])]);
    assert_eq!((rack.master, rack.eq_on), (0.8, true), "the master and the EQ were not effect fields");
}

#[test]
fn a_v17_document_never_writes_the_legacy_fields() {
    // The legacy fields are read-only: a build that wrote them back would keep a second answer alive in every file it saved.
    let state = SavedState::default();
    let text = serde_json::to_string(&state).unwrap();
    for legacy in ["reverb_on", "reverb_size", "delay_on", "delay_time", "verb_send", "delay_send", "global_send",
                   "global_delay_send", "verb_pre"] {
        assert!(!text.contains(legacy), "{legacy} is read-only now");
    }
    assert!(text.contains("\"slots\"") && text.contains("\"sends\"") && text.contains("\"global_sends\""));
}
```

`tests/mixer_live.rs` — the band reads its captions from the catalogue:

```rust
#[test]
fn the_band_draws_each_slot_by_its_kind() {
    // Slot 0 is a reverb and slot 1 a delay at launch, so the band reads as it did — but the words come from the catalogue,
    // which is what makes a picker possible.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState { mixer: true, states: vec![Arc::clone(&shared)], ..PanelState::default() };
    let words = painted_text(&run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]));
    assert!(words.iter().any(|line| line == "TRACK REVERB"));
    assert!(words.iter().any(|line| line == "TRACK DELAY"));
    assert!(words.iter().any(|line| line == "SIZE") && words.iter().any(|line| line == "PRE-DLY"));
    // And the strip's four cells are named for their slots, not for a kind, so a picker change never renames a send.
    for caption in ["TRK1", "GLB1", "TRK2", "GLB2"] {
        assert!(words.iter().any(|line| line == caption), "{caption}");
    }
}
```

- [ ] **Step 2: Run them to fail**

Run: `cd rust && cargo test --workspace`
Expected: FAIL — `unresolved import acid_app::effects`, `no field slots`, `no field sends`.

- [ ] **Step 3: Implement**

The catalogue; `EffectSlot` in `state.rs` beside `AtomicF32`, every access `Ordering::Relaxed` as the neighbours are; `SharedState` and `GlobalMix` swap their bespoke effect fields for the slots and the two send arrays; `EffectEngine` in `audio/mixer.rs` with `Reverb` and `Delay` arms (the four others arrive with their tasks, so no `_` arm is ever written); `reconcile` compares each slot's kind with the built engine's and rebuilds on a difference, clearing the outgoing one; `render_slot` feeds both slots from `tapped` and the strip's `sends`, and the rack's two from `global_sends`. In `persist`, `SavedSlot` and the fold: each old field onto its slot's position, the two old rack sends onto `global_sends`, `skip_serializing` on all fourteen and ten. In the panel, `Effect` becomes the band's three columns (`slot 0 | slot 1 | EQ`), the heading is `TRACK <kind.label()>` / `GLOBAL <kind.label()>`, and the row draws `kind.knobs()` and `kind.switches()`. The strip's four cells become `TRK1 GLB1 TRK2 GLB2`, and the four send tips' titles become `TRK1 SEND`, `GLB1 SEND`, `TRK2 SEND`, `GLB2 SEND` in the same commit — a control's words move with the control, and `the_four_send_cells_are_named_for_their_slots` is the test that reads them. The four section tips become the four slot tips, each carrying `kind.says()` as its `text_with` detail line.

- [ ] **Step 4: Run the tests and the gates**

Run: `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS, and `the_console_still_writes_these_bytes` **untouched and green** — the round's own proof that the refactor moved no sample. If it fails, the launch positions in `EffectKind::launch()` disagree with the file's defaults; fix the catalogue, never the fixture.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(console): an effect is a slot — one catalogue, one shape, and the v16 migration"
```

---

### Task 2: The pool at eighteen

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Mixer::new`'s lines, `Add a line`'s owner, the orphan)
- Test: `rust/crates/acid-app/tests/mixer.rs` (`the_delay_pool_is_sized_once` grows, and a new one for the worst case)

**Interfaces:**
- Produces: `Mixer::delay_pool_len() == MAX_DEVICES * 2 + 2 + MAX_DEVICES * 2` — eighteen at four devices: two lines per strip, the rack's two, and two parked per device for its tails. `the_delay_pool_is_sized_once` (today `MAX_DEVICES + 1 + MAX_DEVICES`) moves with it.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn every_slot_can_be_a_delay_at_once() {
    // The worst case the picker makes reachable: both slots of every strip and both of the rack's are delays — ten live lines —
    // and the parked ones are still there for the tails of devices that go.
    let rack = rack_of(MAX_DEVICES);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    assert_eq!(mixer.delay_pool_len(), MAX_DEVICES * 2 + 2 + MAX_DEVICES * 2);
    for device in rack.devices() {
        for slot in [0, 1] {
            device.state.slots[slot].set_kind(EffectKind::Delay);
            device.state.slots[slot].set_on(true);
            device.state.sends[slot].set(1.0);
        }
    }
    let global = rack.global_arc();
    for slot in [0, 1] {
        global.slots[slot].set_kind(EffectKind::Delay);
        global.slots[slot].set_on(true);
    }
    rack.set_transport(Transport::Playing);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    // Every slot got a line, so every slot echoed: ten delays fed for eight blocks is ten passes a block.
    assert!(mixer.delay_passes() >= 10 * 8, "a slot went without a line: {}", mixer.delay_passes());
}
```

- [ ] **Step 2: Run it to fail**

Run: `cd rust && cargo test -p acid-app --test mixer every_slot_can_be`
Expected: FAIL — the pool is nine and the assertion is eighteen.

- [ ] **Step 3: Implement**

`Mixer::new` lays `2 * MAX_DEVICES` strip lines, the rack's two, and `2 * MAX_DEVICES` parked; `delay_pool_len` derives its count from the vectors it built rather than a literal. The orphan carries both of a removed device's engines and both of their lines, so a leave still fades and still returns its two lines.

- [ ] **Step 4: Gates as Task 1, plus `cargo test -p acid-app --test no_alloc`.** Eighteen lines of 3.2 s stereo is about 22 MB, and the eco path about 14 MB; run the suite with `--release` once to be sure the open is still quick.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(mixer): eighteen delay lines, so every slot can be a delay at once"
```

---

### Task 3: The picker

**Files:**
- Create: `rust/crates/acid-app/src/ui/effect_picker.rs` (the card: rect, rows, draw)
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (the module, `PanelState::effect_picker`, the draw call after the band, the Escape rung)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (the heading is the door; the row's spare keys follow the kind)
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs` (`escape`'s rung above the device card)
- Test: `rust/crates/acid-app/tests/mixer_live.rs`

**Interfaces:**

```rust
// acid_app::ui
pub struct SlotTarget { pub slot: usize, pub global: bool }
// PanelState: pub effect_picker: Option<SlotTarget>

// acid_app::ui::effect_picker
pub fn picker_rect(panel: Rect, s: f32) -> Rect;
pub struct PickerRows { pub kinds: Vec<Rect>, pub close: Rect }
pub fn picker_rows(area: Rect, s: f32) -> PickerRows;
#[must_use]
pub fn draw(ui: &mut Ui, state: &mut PanelState, panel: Rect, s: f32) -> Option<EffectKind>;  // Some = picked
```

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_heading_opens_the_picker_and_a_row_sets_that_rows_kind() {
    let ctx = Context::default();
    let global = Arc::new(GlobalMix::default());
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        states: vec![Arc::clone(&shared)],
        global: Arc::clone(&global),
        ..PanelState::default()
    };
    let band = ui::mixer_panel::band_rects(upper_band());

    // The **rack's** row heading, so a picker that set the selected strip instead would fail here.
    let heading = band.columns[0][1].heading.center();
    common::click_in(&ctx, design_screen(), &mut panel, &shared, heading, Modifiers::NONE);
    assert_eq!(panel.effect_picker, Some(ui::SlotTarget { slot: 0, global: true }));

    // Rows are in catalogue order: DELAY is the second.
    let rows = ui::effect_picker::picker_rows(
        ui::effect_picker::picker_rect(ui::layout::mixer_areas(ui::layout::layout(design_screen()).knobs.area).band, 1.0),
        1.0,
    );
    common::click_in(&ctx, design_screen(), &mut panel, &shared, rows.kinds[1].center(), Modifiers::NONE);
    assert_eq!(global.slots[0].kind(), EffectKind::Delay, "the rack's first slot is a delay now");
    assert_eq!(shared.slots[0].kind(), EffectKind::Reverb, "and the strip's first slot is untouched");
    assert!(panel.effect_picker.is_none(), "picking closes the card");
}

#[test]
fn a_kind_change_on_the_face_redraws_that_row_and_cuts_the_tail() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState { mixer: true, states: vec![Arc::clone(&shared)], ..PanelState::default() };
    shared.slots[1].set_kind(EffectKind::Reverb);      // slot 1 becomes a second reverb
    shared.slots[1].set_knob(0, 0.2);                  // and keeps a position from the delay, not the reverb's launch
    let words = painted_text(&run_frame(&ctx, design_screen(), &mut panel, &shared, vec![]));
    assert_eq!(words.iter().filter(|line| *line == "TRACK REVERB").count(), 2, "both columns are rooms now");
    assert!(words.iter().any(|line| line == "SIZE"), "the reverb's captions, not the delay's");
    assert_eq!(shared.slots[1].knob(0), 0.2, "the knob stayed where the delay left it");
    assert!(!words.iter().any(|line| line == "PING"), "a reverb has no spare keys");
}
```

- [ ] **Step 2: Run them to fail** — `cannot find struct SlotTarget`, `no field effect_picker`.

- [ ] **Step 3: Implement**

The card in the device picker's shape: a shield over the panel, a title naming the target (`TRACK EFFECT 1`, `GLOBAL EFFECT 2`, …), one row per `EffectKind::ALL` in order with the current one marked, and `CLOSE`. The heading becomes an `interact` that sets `state.effect_picker`; `draw` returns the picked kind and the caller writes `slot.set_kind`. `escape` gains a rung above the device card, because the card is painted last. The row's spare keys draw only where the kind has switches; where it has none, the two rects are left unpainted and unhit-tested, so a click cannot land on a key that is not there.

- [ ] **Step 4: Gates as Task 1, plus `./docs/guide/check.sh`.** Its pins survive this task: `TRACK DELAY`, `FDBK`, `PING` and `GLOBAL DELAY` are what make a delay a delay, and at launch both slots still are what the book says they are. What the *prose* still calls `VERB`/`GLB`/`DLY`/`GDL` is Task 9's, and the task that reaches it is the one that must leave it true — so if `check.sh` fails here, the pin is genuinely stale and is fixed in task 9's commit *before* the branch leaves this task red. No task ends with a red gate.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(panel): the heading is the picker, and the band draws what a slot is"
```

---

### Task 4: CHORUS

**Files:** create `rust/crates/acid-core/src/chorus.rs`, `rust/crates/acid-core/tests/chorus.rs`; modify `acid-core/src/lib.rs`, `acid-app/src/effects.rs` (the `Chorus` variant), `acid-app/src/audio/mixer.rs` (`EffectEngine::Chorus`)

**Interfaces:**
- Produces: `Chorus::new(sample_rate: f32) -> Chorus`; `set(&mut self, on: bool, rate: f32, depth: f32, tone: f32)` (knob positions); `process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32])`; `is_silent(&self) -> bool`; `clear(&mut self)`.

- [ ] **Step 1: Write the failing tests**

```rust
const RATE: f32 = 48_000.0;

fn a_tone(samples: usize) -> Vec<f32> {
    (0..samples)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
        .collect()
}

fn through(rate: f32, depth: f32) -> (Vec<f32>, Vec<f32>) {
    let mut chorus = Chorus::new(RATE);
    chorus.set(true, rate, depth, 1.0);
    let input = a_tone(24_000);
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    chorus.process(&input, &mut l, &mut r);
    (l, r)
}

#[test]
fn a_bypassed_chorus_is_exact_silence() {
    let mut chorus = Chorus::new(RATE);
    chorus.set(false, 0.5, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 1_024], vec![0.0; 1_024]);
    chorus.process(&vec![0.3f32; 1_024], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
}

#[test]
fn the_two_sides_differ() {
    // The width is the reason to have a chorus: the strip's send is mono, and this is what comes back from it.
    let (l, r) = through(0.4, 0.6);
    let difference: f32 = l.iter().zip(&r).map(|(a, b)| (a - b).abs()).sum();
    assert!(difference > 1.0, "the two sides are one signal: {difference}");
}

#[test]
fn depth_moves_the_lag_and_none_does_not() {
    // With DEPTH at zero the wet is a fixed short delay, so it correlates with the input at that lag; the more the lag moves,
    // the less it correlates.
    let correlation = |depth: f32| {
        let (l, _) = through(0.4, depth);
        let input = a_tone(24_000);
        let lag = (RATE * 0.010) as usize;
        l.iter().skip(lag).zip(&input).map(|(wet, dry)| wet * dry).sum::<f32>() / (24_000 - lag) as f32
    };
    assert!(
        correlation(0.0) > correlation(1.0).abs() * 1.5,
        "DEPTH must move the lag: {} against {}",
        correlation(0.0),
        correlation(1.0)
    );
}

#[test]
fn a_decayed_chorus_reports_silent() {
    let mut chorus = Chorus::new(RATE);
    chorus.set(true, 0.5, 0.5, 1.0);
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    for _ in 0..40 {
        chorus.process(&vec![0.0; 4_800], &mut l, &mut r);
    }
    assert!(chorus.is_silent());
}
```

- [ ] **Step 2: Run them to fail** — `unresolved import acid_core::chorus`.

- [ ] **Step 3: Implement** `chorus.rs`: two 25 ms lines, one tap per side with linear interpolation, the length modulated by an LFO (0.05…8 Hz from `RATE`, swing 0…10 ms from `DEPTH`), the right side's LFO a quarter cycle behind; `TONE` a one-pole in the wet; `on == false` exact silence and a cleared state; nothing allocated after `new`. Add the `Chorus` variant to `EffectKind` (label `CHORUS`, knobs `["RATE", "DEPTH", "TONE"]`, no switches, `says()` a sentence naming them) and the engine arm that sets it from the slot's three positions.

- [ ] **Step 4: Gates as Task 1, plus `cargo test -p acid-core --test chorus` and `-p acid-app --test no_alloc` with the chorus live.**

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(core): a chorus — a short line, two sides, one LFO apart"
```

---

### Task 5: DRIVE

**Files:** create `rust/crates/acid-core/src/drive.rs`, `tests/drive.rs`; modify `acid-core/src/lib.rs`, `acid-app/src/effects.rs`, `audio/mixer.rs`

**Interfaces:** `Drive::new(sample_rate: f32)`; `set(&mut self, on: bool, drive: f32, tone: f32, bias: f32)`; `process`; `is_silent`; `clear`. Catalogue: `DRIVE`, knobs `["DRIVE", "TONE", "BIAS"]`, no switches.

- [ ] **Step 1: Write the failing tests**

```rust
/// Energy at `hz` in `samples`, by a one-bin DFT: enough to say a harmonic arrived.
fn energy_at(samples: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, sample) in samples.iter().enumerate() {
        let phase = std::f32::consts::TAU * hz * i as f32 / 48_000.0;
        re += sample * phase.cos();
        im -= sample * phase.sin();
    }
    (re * re + im * im).sqrt() / samples.len() as f32
}

fn drive_a_tone(drive: f32, bias: f32) -> Vec<f32> {
    let mut shape = Drive::new(48_000.0);
    shape.set(true, drive, 1.0, bias);
    let input: Vec<f32> = (0..24_000)
        .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / 48_000.0).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    shape.process(&input, &mut l, &mut r);
    l[12_000..].to_vec()      // past the first quarter second, where the tone filter has settled
}

#[test]
fn drive_brings_harmonics_and_none_does_not() {
    let clean = energy_at(&drive_a_tone(0.0, 0.0), 3_000.0);
    let dirty = energy_at(&drive_a_tone(1.0, 0.0), 3_000.0);
    assert!(dirty > clean * 4.0, "the third harmonic must arrive: {dirty} against {clean}");
}

#[test]
fn bias_brings_the_even_harmonics() {
    // A symmetric clip makes odd harmonics only; BIAS offsets the input so the second arrives, which is what makes it sound
    // like a valve rather than a fuzz.
    let symmetric = energy_at(&drive_a_tone(1.0, 0.0), 2_000.0);
    let asymmetric = energy_at(&drive_a_tone(1.0, 1.0), 2_000.0);
    assert!(asymmetric > symmetric * 2.0, "BIAS is what adds the evens: {asymmetric} against {symmetric}");
}

#[test]
fn full_drive_is_loud_and_finite() {
    // The bus may not carry a NaN: a waveshaper that runs away is a dead console, and this one is fed by a send at unity.
    let samples = drive_a_tone(1.0, 1.0);
    assert!(samples.iter().all(|sample| sample.is_finite() && sample.abs() < 4.0), "the ceiling must hold");
}

#[test]
fn a_bypassed_drive_is_exact_silence() {
    let mut shape = Drive::new(48_000.0);
    shape.set(false, 1.0, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    shape.process(&vec![0.5f32; 256], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
}
```

- [ ] **Step 2–5:** fail; implement (input gain into a soft clip, `TONE` after it, `BIAS` offsetting the input before the clip and a DC blocker after it so the offset cannot walk the strip); gates; commit `feat(core): a drive — parallel dirt with a bias for the even harmonics`.

---

### Task 6: PHASER

**Files:** create `rust/crates/acid-core/src/phaser.rs`, `tests/phaser.rs`; modify `acid-core/src/lib.rs`, `acid-app/src/effects.rs`, `audio/mixer.rs`

**Interfaces:** `Phaser::new(sample_rate: f32)`; `set(&mut self, on: bool, rate: f32, depth: f32, feedback: f32)`; `process`; `is_silent`; `clear`. Catalogue: `PHASER`, knobs `["RATE", "DEPTH", "FDBK"]`, no switches.

- [ ] **Step 1: Write the failing tests**

```rust
fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// The wet's loudest window over its quietest across one LFO cycle: a sweeping notch makes the level rise and fall, and a
/// stationary filter would give 1.0.
fn sweep_ratio(rate: f32, depth: f32) -> f32 {
    let mut phaser = Phaser::new(48_000.0);
    phaser.set(true, rate, depth, 0.5);
    let input: Vec<f32> = (0..48_000)
        .map(|i| (std::f32::consts::TAU * 800.0 * i as f32 / 48_000.0).sin() * 0.5)
        .collect();
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    phaser.process(&input, &mut l, &mut r);
    let window = 4_800;
    let levels: Vec<f32> = l[window..].chunks(window).map(rms).collect();
    let high = levels.iter().cloned().fold(0.0f32, f32::max);
    let low = levels.iter().cloned().fold(f32::MAX, f32::min);
    high / low.max(1e-9)
}

#[test]
fn the_sweep_moves_a_notch() {
    assert!(sweep_ratio(2.0, 0.8) > 2.0, "a phaser must sweep: {}", sweep_ratio(2.0, 0.8));
}

#[test]
fn depth_opens_the_sweep_and_none_closes_it() {
    let closed = sweep_ratio(2.0, 0.0);
    let open = sweep_ratio(2.0, 1.0);
    assert!(open > closed * 1.5, "DEPTH is the sweep's reach: {open} against {closed}");
}

#[test]
fn a_bypassed_phaser_is_exact_silence() {
    let mut phaser = Phaser::new(48_000.0);
    phaser.set(false, 0.5, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    phaser.process(&vec![0.5f32; 256], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    phaser.set(true, 0.5, 0.5, 0.5);
    phaser.clear();
    for _ in 0..40 {
        phaser.process(&vec![0.0; 4_800], &mut l, &mut r);
    }
    assert!(phaser.is_silent());
}
```

- [ ] **Step 2–5:** fail; implement (four first-order allpasses swept by an LFO, `FDBK` around them, the right side's LFO offset a quarter cycle); gates; commit `feat(core): a phaser — four allpasses and a sweep`.

---

### Task 7: CRUSH

**Files:** create `rust/crates/acid-core/src/crush.rs`, `tests/crush.rs`; modify `acid-core/src/lib.rs`, `acid-app/src/effects.rs`, `audio/mixer.rs`

**Interfaces:** `Crush::new(sample_rate: f32)`; `set(&mut self, on: bool, bits: f32, rate: f32, tone: f32)`; `process`; `is_silent`; `clear`. Catalogue: `CRUSH`, knobs `["BITS", "RATE", "TONE"]`, no switches.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_crush_quantises_to_the_bits_it_says() {
    let mut crush = Crush::new(48_000.0);
    crush.set(true, 0.0, 0.0, 1.0);      // the fewest bits, no hold
    let input: Vec<f32> = (0..4_800).map(|i| i as f32 / 4_800.0).collect();
    let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
    crush.process(&input, &mut l, &mut r);
    let mut levels = l.clone();
    levels.sort_by(|a, b| a.partial_cmp(b).unwrap());
    levels.dedup();
    assert!(levels.len() <= 32, "fewest BITS is at most 32 levels: {}", levels.len());
}

#[test]
fn rate_holds_each_sample() {
    let changes = |rate: f32| {
        let mut crush = Crush::new(48_000.0);
        crush.set(true, 0.5, rate, 1.0);
        let input: Vec<f32> = (0..4_800).map(|i| (i as f32 * 0.7).sin()).collect();
        let (mut l, mut r) = (vec![0.0; 4_800], vec![0.0; 4_800]);
        crush.process(&input, &mut l, &mut r);
        l.windows(2).filter(|pair| pair[0] != pair[1]).count()
    };
    assert!(changes(0.0) > changes(1.0) * 4.0, "the hold must thin the changes out");
}

#[test]
fn a_bypassed_crush_is_exact_silence() {
    let mut crush = Crush::new(48_000.0);
    crush.set(false, 0.5, 0.5, 0.5);
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    crush.process(&vec![0.5f32; 256], &mut l, &mut r);
    assert!(l.iter().chain(&r).all(|sample| *sample == 0.0));
}
```

- [ ] **Step 2–5:** fail; implement (quantise to the levels `BITS` names — four at the bottom, sixteen at the top — hold each sample for the multiple `RATE` names, `TONE` a one-pole after); **pin the finished catalogue** in `src/effects.rs` — `assert_eq!(EffectKind::ALL, [EffectKind::Reverb, EffectKind::Delay, EffectKind::Chorus, EffectKind::Drive, EffectKind::Phaser, EffectKind::Crush])`, because the kind's index is a save-file fact and this is the one place the whole order is stated; gates; commit `feat(core): a crush — bits, a hold, and a tone to tame it`.

---

### Task 8: `Tab`, and the words for what moved

**Files:**
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (the picker's tip — the send tips' titles moved with the captions in Task 1)
- Modify: `rust/crates/acid-app/src/ui/effect_picker.rs` (the heading's and `CLOSE`'s tips)
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs` (`Handled::Face`, `is_panel_key` learns `Tab`, `handle` toggles the console)
- Modify: `rust/crates/acid-app/src/ui/help.rs` (the card's `Tab` line)
- Test: `src/ui/dispatch.rs`'s own tests, `tests/mixer_live.rs`

**Interfaces:**
- Produces: `tips::Control::MixSlotPicker`; `dispatch::Handled::Face` — a key that changed which face the panel shows, which `main` acts on only after the frame.

- [ ] **Step 1: Write the failing tests**

In `dispatch.rs`, beside the card-modality test:

```rust
#[test]
fn tab_swaps_the_console_and_a_card_takes_the_key_first() {
    let shared = lit_shared();
    let mut bank = PatternBank::factory();
    let mut panel = PanelState::default();
    let tab = KeyPress { key: Key::Tab, shift: false, ctrl: false };

    assert_eq!(handle(tab, &mut panel, &shared, &mut bank), Handled::Face);
    assert!(panel.mixer, "Tab puts the console up");
    assert_eq!(handle(tab, &mut panel, &shared, &mut bank), Handled::Face);
    assert!(!panel.mixer, "and takes it down");

    panel.open_device_card(0);
    assert_eq!(handle(tab, &mut panel, &shared, &mut bank), Handled::Nothing);
    assert!(!panel.mixer, "a card owns the key while it is up");
}

#[test]
fn tab_is_a_panel_key_and_a_held_one_does_not_repeat() {
    // It is in `is_panel_key`, or the event never becomes a press; and it must not repeat, or a held Tab would strobe the face.
    assert!(is_panel_key(Key::Tab, DeviceKind::Acid, false, false));
    let held = Event::Key {
        key: Key::Tab,
        physical_key: None,
        pressed: true,
        repeat: true,
        modifiers: Modifiers::NONE,
    };
    assert!(presses(&[held], DeviceKind::Acid).is_empty());
}
```

In `tests/mixer_live.rs`, the words:

```rust
#[test]
fn the_pickers_door_and_its_rows_are_tipped() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState { mixer: true, states: vec![Arc::clone(&shared)], ..PanelState::default() };
    let band = ui::mixer_panel::band_rects(upper_band());
    let heading = band.columns[1][0].heading.center();
    let tip = hover(&ctx, &mut panel, &shared, design_screen(), heading);
    assert!(tip.contains("EFFECT"), "the heading says what it opens: {tip}");
    assert!(tip.contains("REVERB"), "and the kind this slot is: {tip}");
}

#[test]
fn the_four_send_cells_are_named_for_their_slots() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState { mixer: true, states: vec![Arc::clone(&shared)], ..PanelState::default() };
    let strip = layout::mixer_areas(layout::layout(design_screen()).knobs.area).strips;
    let rects = ui::mixer_panel::strip_rects(strip, 1)[0];
    for (at, title) in [
        (rects.verb.center(), "TRK1"),
        (rects.verb_global.center(), "GLB1"),
        (rects.delay.center(), "TRK2"),
        (rects.delay_global.center(), "GLB2"),
    ] {
        let tip = hover(&ctx, &mut panel, &shared, design_screen(), at);
        assert!(tip.contains(title), "{title} must be in its tip: {tip}");
    }
}
```

- [ ] **Step 2: Run them to fail** — `Handled::Face` does not exist; `hint` no tip.

- [ ] **Step 3: Implement**

`Tab` is a **panel key, not a `Shortcut`**: `shortcuts::apply` has no `PanelState`, and the key changes which face is up, so it is answered in `handle` beside `F3` and `Escape` — the `Escape` precedent, where the panel-level rung lives in `dispatch` so it can be tested without a window. It is added to `is_panel_key`, refused while `panel.a_card_is_up()`, and returns `Handled::Face`. Nothing else in the panel takes `Tab`; egui's focus traversal has no focusable widget on this face (the text fields are all inside cards, which refuse the key), so a press only swaps the console. Say that in the doc comment, because it is the one thing that would silently change. The picker's tip names the kind (`Tip::text_with` takes the computed line). The four send tips were re-titled with their captions in Task 1, so nothing here moves them again.

- [ ] **Step 4: Gates as Task 1, plus `./docs/guide/check.sh`.**

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(panel): every slot has its words, and Tab swaps the face"
```

---

### Task 9: The book, the pictures, the ear and the wishlist

**Files:**
- Modify: `docs/guide/src/25-the-effects.md` (slots, the picker, the six characters, the sends), `24-the-mixer.md`, `20-reference.md`, `SUMMARY.md` if a page is added, `check.sh` (its pins), `src/img/README.md`, `EAR_TESTING.md`, `plans/future/wishlist.md`, `plans/phase 11/01-the-effects.md` if it claims the send row's old words
- Create: `docs/guide/src/img/effect-picker.png`; retake `docs/guide/src/img/mixer.png`

- [ ] **Step 1: Write the page.** `25-the-effects.md`: what a slot is and that its heading chooses; then the six characters one at a time — what each is for and its three knobs; then the sends (`TRK1`/`GLB1`/`TRK2`/`GLB2`, always at the strip's one `PRE`/`POST`); then what a kind change does: the knobs stay where they are and the tail is cut. A cross-reference from `24-the-mixer.md`, whose `VERB`/`GLB`/`DLY`/`GDL` sentences now name the new captions.
- [ ] **Step 2: Retake the pictures** the way `AGENTS.md` says — a fresh `TAKKA_ACID_DATA_DIR`, an `Xvfb` whose `DISPLAY=:N xdotool getdisplaygeometry` says `2000 1400` or more (check *before* launching: a taken display silently gives 1280 × 800), `getwindowgeometry` `1960x1340`, the pointer parked away from the panel. `mixer.png` is retaken because the captions moved; `effect-picker.png` shows the card open on a slot that is not the launch kind.
- [ ] **Step 3: Pin the facts** in `check.sh`: `SLOT`/`EFFECT`, the six kind names, `TRK1`, `Tab`, and the sentence about a kind change keeping the knobs. Add a `gone_re` for each retired claim (`VERB`, `GDL`, and the old send titles) so a page cannot keep the old words.
- [ ] **Step 4: The ear check** in `EAR_TESTING.md`: each of the four new characters by ear — what to listen for and what to move; the picker in use; and a version-16 song that must sound unchanged apart from the new kinds it never had.
- [ ] **Step 5: The wishlist.** *Choosing effects per track* leaves (this round is it). **Inserts, and a mix knob per slot** arrive, each with what would move and what it costs — the insert note carries the reason the track's two are sends: the send knob already is the mix, and a slot returns stereo where the strip is mono. Per-send `PRE`/`POST` stays.
- [ ] **Step 6: Gates and commit** — `cargo test --workspace`, clippy, fmt, `./docs/guide/check.sh`; `docs(guide): the picker — six characters and a slot each`.

---

## Progress


- **The design is approved** (`01-the-picker.md`, 2026-12-10). Branch `phase-12-picker`, cut from `phase-11-effects@917f01c`
  (which carries the send-tap round, not yet on main — the picker's PR is stacked on it).
- **Task 1 complete** (`e8db09c`). `effects::EffectKind` (two kinds, the other four arrive with their tasks), `state::EffectSlot`,
  `EffectSlot`-backed `SharedState` and `DeviceMix`, the mixer's `Engine`/`StripEffect`/`RackEffect`, the band's `Column`, and
  `SAVE_VERSION` 17 with the fourteen-and-ten legacy fields folded on load. **`the_console_still_writes_these_bytes` passed
  untouched** — the refactor moved no sample. The migration is tested against `tests/fixtures/session_v16.json`, which the
  pre-refactor build wrote itself. Two bugs were found by the task's own tests and fixed: a v14 document's fold landed on zeros
  (the legacy fields needed the version-16 launch values as their serde defaults), and the rack's returns ran on a shut send and
  left a 1e-19 denormal on the bus (the gate is now the strip's). Its rulings are below, moved here from the scratch ledger when that
  workspace was retired — the plan is the record, and `.superpowers/` is not in git.

  - **RED:** the behavioural tests were written first and watched fail — `E0432 unresolved import acid_app::effects`, nine `E0609 no
    field slots on SharedState`, two on `GlobalMix`. The catalogue's own two tests are content pins written with the data they pin
    (there is no behaviour to watch fail); every other test in the task was RED before its code.
  - The fixture `tests/fixtures/session_v16.json` was written by the **pre-refactor** build (a throwaway test, run once, deleted), so
    the migration is tested against bytes a version-16 build really wrote, not against a reading of one.
  - **Ruling:** `Column::Slot(usize)` + `Column::Eq`, not `Slot0`/`Slot1` variants with a `match` returning 0 and 1 — the position is
    carried, never restated. **Cost if wrong:** a column and a slot can disagree only if someone edits `Column::ALL` without the band.
  - **Ruling:** the band draws **nothing** on a frame with no strip behind it (the well only), where the old code drew zero-filled rows.
    `main` fills the mirror before the first draw, so it is a first-frame path. **Cost if wrong:** one frame of a bare well.
  - **Ruling:** `sends_pre` is written as `sends_pre` from version 17, with `verb_pre` as a `#[serde(alias)]`; the guard checks both
    directions. **Cost if wrong:** a build between v16 and this one writes a name this build reads anyway.
  - **Ruling:** the band has **two** section tips per row-pair (`MixTrackSlots`, `MixGlobalSlots`), not one per column: the strip's two
    slots are one section, because a slot's *words* move with its kind and its explanation does not. `MixTrackReverb`,
    `MixTrackDelay`, `MixGlobalReverb`, `MixGlobalDelay` and the delay's two key tips leave with it (Task 8 gave the heading its own
    `MixSlotPicker` and the picker its rows' `EffectKind`). **Cost if wrong:** a player hovering one kind's knob reads about both slots.
  - **Bug found by `a_v14_file_loads_at_todays_sound_and_a_v15_mix_round_trips`:** a document older than the legacy fields (v14) folds
    them from `f32::default()` — zero — so its room opened with `SIZE` at 0 and its echo at no time. The legacy fields carry the
    version-16 launch values as their serde defaults now, so a v14 song opens on the launch slots, which is how it sounded.
  - **Bug found by `the_rack_sends_follow_the_same_pair`:** the first `render_rack` gate was `if !on && engine.is_silent()`, so a rack
    reverb left *on* with every send shut still ran and put 3.9e-19 on a silent bus. The gate is now the strip's (the shape this
    round's review then fixed on the strip side: input gated on `ON`, the tail term not).
  - The pool was `2 * MAX_DEVICES + 2` in Task 1 and Task 2 raised it to eighteen for the picker's worst case.
  - Files touched beyond the plan's list: the six test files the sweep moved off the twelve bespoke cells onto the slots, and
    `tests/rack_recall.rs`/`tests/restore.rs` (mechanical follow-ons of the rename).
- **Task 2 complete** (`8f423e8`). The pool is `4 * MAX_DEVICES + 2` — eighteen at four devices — with `every_slot_can_be_a_delay_at_once`
  proving ten live lines (both slots of four strips and both of the rack's) and `delay_passes` counting the rack's as well as the
  strips'.
- **Task 3 complete.** The heading is the door and the card is `ui::effect_picker`. `SlotTarget` names a slot (which carrier, which
  half), `picker_rect`/`picker_rows` lay the card out from the band it opens over, and `draw` returns the kind a row was picked for.
  The card is painted **after** the device picker — so Escape's new rung sits above it — and the heading's interact is registered
  before its row's keys, so `FREE` and `PING` still take the clicks under the heading (the existing rack-delay test proves it).
  Five new live tests: the heading's target on the **rack's** row, the row redrawing on a kind change with the knobs kept, CLOSE,
  Escape's rung, and both hover helps; the modal sweep gained the card. Two rulings, in the ledger: the brief's "no `PING` at all"
  assertion was wrong (the rack's launch delay keeps its keys — now pinned as exactly one), and `EffectKind::says()` had no caller
  (a rule-9 finding carried from Task 1) and is now the computed detail line on the heading and the picker rows.
- **Task 4 complete.** `acid_core::chorus`: one 24 ms line, two taps a quarter-cycle apart, `RATE` in hertz (log 0.05…8 Hz),
  `DEPTH` swinging ±10 ms around a 12.5 ms centre, `TONE` a one-pole in the wet path, off = exact silence and a cleared line.
  `EffectKind::Chorus` is appended (index 2), `Engine::Chorus` built in `build_engine` — the path that already allocates — and
  `tests/no_alloc` renders a thousand blocks with one live at zero allocations. Three rulings: the brief's "two 25 ms lines" is
  **one line and two taps** (the send is mono, so a second line is the same bytes twice; the width is the two lags); the brief's
  DEPTH test probed a 10 ms lag but the base is 12.5 ms, so the probe now reads `chorus::BASE_SECONDS`; and Task 1's "no two kinds
  share a caption" was **wrong against the design's own table** (`TONE` is four kinds'), so it now asserts captions are distinct
  *within* a kind. `rate_hz` is `pub` so "hertz, not divisions" has a test and a caller.
- **Task 5 complete — with a name change.** The console's `DRIVE` is `acid_core::shaper::Shaper`, **not** `acid_core::drive::Drive`:
  `drive.rs` is already the 303's own drive stage (mono `process(x)`, `set_amount`, per voice, before the limiter) and `tests/drive.rs`
  already tested it — the brief's file name collided with a shipped module. I overwrote `tests/drive.rs` before noticing and restored it
  from git in the same turn, before any commit; nothing of the round's is in that file. The shaper reuses `drive::soft_clip` (one answer
  to "what a soft clip is"), and the engine variant stays `Engine::Drive(Shaper)` so the face's word and the enum agree. Chain:
  `gain → +bias → soft clip → DC block → tone`, normalised by `soft_clip(gain)` the way the 303's stage is. Four tests beyond the brief's
  four: TONE darkens the harmonics, `is_silent` after the filters settle, both sides are the same signal (it is a mix colour, not a
  widener), and the bias leaves no DC on the return. `tests/no_alloc` gained the drive window beside the chorus's.
- **Task 6 complete.** `acid_core::phaser`: four first-order allpasses per side, summed with the input — the sum *is* the effect, and
  it is why this one is not wet-only in the way the room and the echo are — with `RATE` (the chorus's own hertz curve), `DEPTH` in
  octaves around a 600 Hz centre, and `FDBK` capped at 0.9 so a loop of unity-gain allpasses cannot run away. `EffectKind::Phaser`
  is index 4; `tests/no_alloc` gained the phaser window. Two rulings: the brief's sweep probe used a 4 800-sample window, which is
  longer than the LFO's own period at the rate it probes (8 Hz = 6 000 samples a cycle), so it averaged the notch away and every
  setting measured stationary (1.14 against the required 2.0) — the window is now 480 samples, ten cycles of the probe tone; and the
  LFO curve moved from `chorus::rate_hz` to `param::lfo_rate_hz` (`LFO_MIN_HZ`/`LFO_MAX_HZ`), because the phaser's `RATE` is the same
  knob and a second copy is a second answer.
- **Task 7 complete — the catalogue is finished.** `acid_core::crush`: `BITS` 4…16 bits (16…65 536 levels), `RATE` a 1…64-sample
  hold, `TONE` a one-pole after both; one held sample and one filter word, no buffers. `EffectKind::Crush` is index 5, and
  `the_finished_catalogue_is_pinned_in_order` now states the whole six-kind order in values (it replaced the prefix assertion — the
  save-file order is pinned once, here). `tests/no_alloc` gained the crush window. Three rulings: the brief's levels probe counted
  distinct values on a *ramp through TONE*, and a one-pole smears every step, so 4 bits measured 66 levels — it now reads the grid at
  steady state (constant inputs, whose settled output is the quantised level: 9 at 4 bits); the brief's TONE probe held each sample 64
  times, which makes a 375 Hz square *below* TONE's darkest corner (500 Hz), so TONE could not touch it (0.5 against 0.49999997) — it
  now probes a Nyquist alternation with no hold, which is what TONE is for; and `BITS`'s range is the brief's "four at the bottom,
  sixteen at the top", so the top of the knob is clean and the rest is a slide into grit.
- **Task 8 complete.** `Tab` toggles the console: `is_panel_key` asks it before either face's list (so `take_presses` takes it out of
  the frame and egui's focus traversal never sees it), `handle` answers it beside `F3`/`Escape`, a card refuses it (`Nothing`), and the
  new `Handled::Face` says what happened — informational, because `main` reads the panel's own `mixer` flag after the frame. The heading
  gained its own tip (`Control::MixSlotPicker`, "EFFECT") whose computed line names the kind and quotes the catalogue; the knobs keep the
  section tip. `Control::EffectKind` still tips the picker's rows. One ruling: the F1 card carried two lies from the earlier rounds — the
  old send captions (`VERB`/`GLB`/`DLY`/`GDL`) and the old band (`REVERB, DELAY, EQ`) — and rewriting them ran into the card's own two
  budgets: a fourth line overflowed at 0.65× by 7.7 px (`the_card_fits_inside_the_panel_at_both_scale_extremes`) and a merged line was
  77 chars against `HELP_LINE_MAX` = 64. The MIX section is three lines again, each under 64, and `PRE/POST` left the card (its own tip
  and the book still say it).
- **Task 9 complete.** `25-the-effects.md` rewritten around slots (the heading is the door, the picker, the six characters one by one, the four
  sends by slot name, what a kind change does); `24-the-mixer.md` gained a `## The slots` section and lost the "a track cannot choose
  which effects it runs" sentence that this round made false; `20-reference.md` gained `Tab`, the four slot-name sends, the picker's
  gestures and the picker's words. `check.sh` pins `SLOT 1`/`SLOT 2`, `TRACK EFFECT 1`, the six kind names, `TRK1`…`GLB2`, `BIAS`,
  `BITS`, `DEPTH`, `Tab`, "The knobs stay where you are" and "The tail is cut", and guards the four retired send captions with
  backticked `gone_re`s. Pictures, on a verified 2000 × 1400 `Xvfb :86` with `getwindowgeometry` `1960x1340`: `mixer.png` retaken,
  `effect-picker.png` new (opened on a slot already switched to `CHORUS`, so the lit row is not the first), `help-card.png` retaken —
  its MIX lines named the old captions and the old band. `img/README.md` records all three and the session; `EAR_TESTING.md` gained ten
  listening checks (a v16 song unchanged, the picker in use, the cut tail, each character, `Tab`, one card at a time); the wishlist's
  picker entry left and **inserts** and **a mix knob per slot** arrived, each with the reason the sends won and what would move.
  Two pins had to follow the round's words rather than change them: `Muting a strip stops it feeding its slots` (was "a reverb") and
  `A rack slot does not feed another` (was "effect") — the facts are the same. **The third finding, at the end:** the guide's own
  pins caught three sentences the rewrite had dropped (`mute takes it away`, the rack-return rule, and the old band names), which is
  what the pin list is for.
- **All nine tasks are done.** The branch is `phase-12-picker` stacked on `phase-11-effects`.

### The branch review (AGENTS.md, at the pull request)

A fresh subagent reviewed the whole branch (`917f01c..d1bbb3e`) against this plan, the design and `AGENTS.md`. It found the plans
faithful and no convention broken in the catalogue/id/alloc/save-file rules, and it blocked on two interaction bugs in the round's
own feature. **Every finding was fixed on the branch, each with a test that failed first:**

- **Two columns of one kind shared every `egui::Id`** — the heading included the column, the rows did not, and the picker is what
  makes two columns of one kind reachable. A drag on the second column wrote *both* slots and the first column's controls were inert.
  Fixed by threading the slot through the three row painters and into every row id. `two_columns_of_one_kind_keep_their_own_controls`
  (live) RED→GREEN: slot 0 had followed slot 1's drag to 0.857, now it stays at 0.5.
- **`Ctrl`+digit while the picker was open re-pointed it at another strip** — a `TRACK` row belongs to the *selected* strip, so the
  card's title went on naming strip 1 while a click wrote strip 2's slot. Fixed in the same rung that closes the device card.
  `a_ctrl_digit_closes_the_effect_picker_rather_than_retargeting_it` RED→GREEN.
- **A switched-off delay was *cut*, not faded** — `render_slot` skipped any slot whose `ON` was off, so the delay's own 50 ms fade
  never ran. The comment above the gate and the page this round rewrote both claimed the fade. Fixed by dropping the `!on` term (every
  other kind clears itself in `set` and is skipped by `is_silent` instead).
  `a_delay_switched_off_fades_its_return_rather_than_cutting_it` RED→GREEN.
- **`==` on a catalogue enum** (`engine.kind() == EffectKind::Delay`) became `Engine::is_delay()`, written out as a `match`.
- **The send tips still named kinds** under slot captions (`TRK1` “its own reverb”) — now “its own first slot”; `MIX MUTE` likewise.
- **`BandRects.columns` was `[[…; 2]; 3]` beside a catalogue** whose doc invited a fourth column: it is `Column::ALL.len()` and
  `std::array::from_fn` now, so the positional `row(0..2, …)` calls are gone too.
- **“slot 1 a room, slot 2 an echo” was written six times**: one `EffectKind::DEFAULT_SLOTS`, read by `state`, `device`, both
  `persist` defaults and the corrupt-kind repair.
- **Two fixtures set legacy fields nothing reads** (`skip_serializing`, and only folded for `version < 17`), so they looked like
  coverage without being it: `a_saved_device` and `rack_recall`'s now set `slots`/`sends`/`global_sends`.
- **Two missing tests added**: a slot kind past the catalogue lands on that row's own kind (the repair was already right — it is now
  pinned), and the picker card is inside the window at 0.65× with every row hittable.

Two spec departures the reviewer could not find ledgered, recorded here: **(a)** the design asked for twelve per-(kind, row) tips;
this ships one tip per section, one for the heading that opens the picker and one for its rows — departure 1 in this Progress plus
Task 8's ruling; **(b)** the spec said a kind index past the catalogue “clamps to the last”, and `from_index` does — but
`sanitize_slot` repairs to **that row's own kind** instead, which is the safer reading (a corrupt byte cannot turn a strip's room
into a crusher) and is what `a_slot_kind_past_the_catalogue_lands_on_that_rows_own_kind` pins.

**The four launch positions**, as promised by this plan's first ruling, each chosen so a fresh pick is audible and not extreme:
`CHORUS` `[0.35, 0.5, 0.7]` (a slow drift at half depth, bright), `DRIVE` `[0.35, 0.7, 0.15]` (a third into the clip, a little bias),
`PHASER` `[0.3, 0.5, 0.35]` (a slow swoosh, the whistle left to the player), `CRUSH` `[0.45, 0.15, 0.75]` (about nine and a half bits
with a ten-sample hold — its first choice was too subtle to hear; see below). They live in `EffectKind::launch`, which is also the
file's `SavedSlot` default.

**From the player's ear, after the review: "I think I can still hear some of the dry" with `PRE`, a slot on `CRUSH` or `DRIVE`, and the send
at maximum.** Measured on a one-strip rack at a steady block, with `PRE`: at a **fader of zero and the send at maximum** the block is the
effect alone (`CRUSH` peak 0.100, `DRIVE` 0.340) — the dry is exactly 0; with the **send shut** at a fader of zero the block is exactly
`0.000000`, which is the one place a dry leak would show, and there is none; and `POST` at a fader of zero is exactly 0 too. So there is
no leak: what a player hears at a *normal* fader is the strip's own dry at unity, because a send is **parallel** — the design's
non-goal is inserts, and the send knob is the wet level *against* the dry, not a replacement for it. Pinned by
`every_new_kind_is_routed_by_the_pair_and_never_leaks_the_dry` (all four characters: effect-alone at a zero fader, exact silence through
a shut send, exact silence on `POST` at a zero fader, dry audible with the send shut).

But the report was right about a real defect, one layer in: **`CRUSH`'s launch was too subtle to be heard.** Its first positions were
twelve bits and no hold, and a twelve-bit quantiser on a 303 line is a near-copy of the dry, so a fresh pick sounded like the dry and
nothing else — a player reads that as a broken effect, not as a subtle one. The launch is now `[0.45, 0.15, 0.75]` — about nine and a
half bits with a ten-sample hold — which is unmistakably a crusher without being a wall. `DRIVE`'s launch was already audible (peak
0.269 against a dry of 0.100) and is unchanged. **No test pins the launch's taste:** a generic "is the launch audible" test was written
and discarded, because it passed with the old launch too — `TONE` alone makes the wet differ from the dry — and any test that did catch
it would have to restate the knob→bits mapping in the catalogue, which is the duplication this repo forbids. The launch is a choice of
the player's ear, recorded here with its numbers.

No finding was deferred and no ruling was overturned. Gates after the fix pass: 92 test binaries green, `clippy -D warnings` clean,
`cargo fmt --check` clean, `./docs/guide/check.sh` → `guide: ok`.

**After the review, from the player's eye:** the delay's `SYNC` and `PING` keys were stacked under the heading and the upper one sat
on the strip's name (`ACID 1`) printed there — the player reported the name was obscured. They now share one row at the foot of the
heading cell, half a heading each, which is wide enough for four capitals even at 0.65×. `the_two_spare_keys_share_one_row_below_the_heading_text`
pins it (the keys' tops equal, side by side, both clear of the heading's two text lines), and `mixer.png`/`delay-column.png` were
retaken because the band's shape is in both. Cost if wrong: the keys are smaller than they were — the player accepted that — and a
fifth letter in a key's caption would be cut by `text::fit` at the small size.

**A visual pass, on the player's word ("it is difficult to see where the effects blocks separate, and also the mixer channels"):** the
strips and the band were one field of `#020202` wells with no edges. A browser mockup (the visual companion) offered four placements and
the player picked **every block**: each channel and each of the band's six cells wears a 1.5 design-px line in `silkscreen` at 0.7 — the
palette's own amber dimmed, so the amber scheme gets a line that belongs to it. `block_outline` draws it and floors the width at **one
device pixel**, because at 0.65× a design pixel is 0.65 of one and the line would shimmer or vanish. `ColumnRects` gained the `cell` rect
the line needs, and the geometry was recomputed: **flush with the strips above** (the first cell's left edge is the strip area's, the last
cell's right edge the master's, replacing the old 10 px inset), rows spaced 8 / 8 / 8 to fill the band's height evenly (it was 14 at the top
and 2 at the foot), and 3 px of padding inside every cell so no caption, key or knob touches its own border. A second pass on the player's
eye then moved the knobs down 2 px (`KNOB_DROP` 4: 4 px of air above a circle against 3.5 below its caption, where it was 2 against 5.5),
put `SYNC`/`PING` on the captions' line (the keys' centres are computed from `KNOB_DROP` and `LABEL_GAP`, the same two constants
`knob_cell` draws with, so they cannot drift apart again), moved the heading text in 2 px (`HEADING_INSET`, with the `text::fit` width
reduced by the same so a long kind cannot overrun), and moved `ON`/`OFF` in 2 px (`KEY_INSET`) while the knobs' span gave up a third gap
it had been subtracting twice — each knob an imperceptible 0.7 px narrower and the gap before the key now the same 6 px as between the
knobs.

Three rulings inside the pass: **four channel boxes whether or not the rack has four machines** (the mockup drew four strips; an empty box
says where the next machine goes, and boxing only the filled one left a wide unmarked void between `ACID 1` and `MASTER`) — cost: a first
run shows three empty boxes; the line's colour and the one-device-pixel floor — cost: a scheme whose `silkscreen` is dark enough would need
a colour of its own; and **the band's flush geometry** replacing the inset — cost: the crop arithmetic the book's own ledger relied on moved
with it, `delay-column.png`'s origin from 644 to 660.

`every_channel_and_every_band_cell_wears_a_line` pins it (every channel, the master and all six cells; the palette's amber at 0.7; at least
one device pixel at 1× and at 0.65×), on a `common::painted_strokes` walker added to the one harness. No prose changed in the book — it
never described how the wells separated — but three pictures did (`mixer.png`, `delay-column.png`, `effect-picker.png`), so they were
retaken and `docs/guide/src/img/README.md` records the pass, including the heading click that moved from 144,852 to 130,840 with the band.
Gates: 92 test binaries green, `clippy -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` → `guide: ok`.
