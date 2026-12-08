# Plan 05 — drag to reorder devices

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:executing-plans`, one commit per task, and a subagent review of
> the branch at the pull request (`AGENTS.md`).

**Goal:** a drag on a strip cell moves that machine to the slot the pointer lets go on. Nothing is renumbered or renamed, the
panel follows the machine that moved, and the next save writes the strip in its new order — so the file needs no change at all.

**Spec:** [`2026-11-25-rack-documents-design.md`](../../docs/superpowers/specs/2026-11-25-rack-documents-design.md), *Drag to
reorder*. The spec leaves the look to the builder ("the lifted cell is a stroke and the destination a marker line") and this
plan settles the geometry, the marker's side, and what a drag that lands nowhere does.

## What is wrong today

- **The strip's order is the rack's order, and nothing can change it.** `Rack::devices` is a `Vec<Device>` in strip order, and
  `Rack` has `add`, `remove`, `select`, `rename` — no way to move one. The only way to reorder is to remove a machine and build
  it again, which loses the patch, the bank and the kit.
- **The file already holds strip order.** `persist::SavedState::devices` is written in `Rack::devices` order and
  `Rack::from_saved` builds them in it, so a reorder is a change to the session and to nothing else: no `SAVE_VERSION` bump,
  no new field, no second sort key.
- **A cell carries two things a drag must not confuse.** Its `egui::Id` is keyed by its **index** (`device-cell-{index}`, which
  is what the hit test and every live test click), while the device itself is its **number**, which survives a removal and is not
  the index. A drag that carried the index would move the wrong machine the moment a removal lands between press and release.
- **The cell's interaction is `Sense::click()`.** `MUTE` and the caret are registered after it and are click-only, so a press on
  either is theirs; the cell's own press is the strip's.

## The design

### The rack

```rust
// acid-app/src/device.rs
impl Rack {
    /// Move the device at `from` so it sits at `to`. Numbers, names and everything else travel with it; the panel stays on the
    /// device it was showing; the bus is republished in the new order. Out of range answers false and changes nothing.
    pub fn move_device(&mut self, from: usize, to: usize) -> bool;
}
```

The body is four lines the signature does not determine: refuse when either index is past the end, remember the **number** of
the selected device, `remove` and `insert`, then put the selection back on that number's new position (which is the moved
device when it was the one on the panel, and the shifted position of another machine otherwise). `publish()`, because
`BusState::slots` is read in order by the mixer and the routers.

### The gesture

`Sense::click_and_drag()` on the cell's existing `device-cell-{index}` id — one interaction with two senses, so no id is
renamed and the drag and the click cannot compete for the hit test. `clicked()` is false after a drag, so the click's
`Request::Select(index)` stays exactly as it is.

`PanelState` gains the drag:

```rust
// acid-app/src/ui/strip.rs
/// The drag in progress: the **number** of the machine being dragged, and the cell it is over now. A drag outlives the frame
/// that started it, so it cannot hold an index — a removal moves every index after its own.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub struct StripDrag {
    pub number: usize,
    pub over: usize,
}
```

`PanelState::strip_drag: Option<StripDrag>`, and in `strip::paint`:

- `drag_started` → `Some(StripDrag { number: cell.number, over: index })`
- `dragged` → `over` becomes the cell the pointer is over, resolved from this frame's `strip_cells` rects; a pointer above or
  below the strip keeps the last cell it was over, and a pointer outside every cell before it ever entered one leaves it where
  it is.
- `drag_stopped` → take it; when `over` is not the dragged device's own index, ask
  `Request::MoveDevice { number, to: over }`. A release on the cell it started from asks nothing, changes nothing and says
  nothing.

`main`'s arm resolves the number against the rack it owns — the panel cannot:

```rust
// main.rs, in `apply_device_request`
device::Request::MoveDevice { number, to } => {
    let Some(from) = self.rack.devices().iter().position(|one| one.number == number) else {
        return; // a removal landed between the press and the release: nothing to move
    };
    let was_on_the_panel = self.rack.selected() == from;
    if from != to && self.rack.move_device(from, to) {
        // The panel follows the machine that moved, which is the whole point of dragging it.
        self.rack.select(to);
        // A reorder of the machine already on the panel is not a device switch, so its bank file survives; arriving at a
        // different one spends it, exactly as a cell click does. One function for the question, `pattern_swap::switched`.
        if was_on_the_panel { panel_ui::pattern_swap::follow(..) } else { panel_ui::pattern_swap::switched(..) };
        // Strip order is what a save writes, so a reorder is a change to the document.
        self.panel.dirty = true;
    }
}
```

### What it looks like

Shapes, never a glyph, and the dragged cell wears its **own** scheme's accent:

- **Lifted:** the dragged cell's rect gains an inset stroke, `2.0 * s` wide, in `p.led_accent`.
- **Destination:** a vertical marker line where the machine will land — the target cell's **left** edge when it moves toward the
  front of the strip, its **right** edge when it moves toward the back, and nothing when it is already where it would land.

Both are decided by one pure function, so the geometry is testable without a window:

```rust
// acid-app/src/ui/strip.rs
/// The marker line a drag paints, from the strip's cells as they are this frame: `None` when the drag would change nothing.
/// A machine moving toward the front lands *before* the cell it is over, so the line is that cell's left edge; one moving
/// toward the back lands *after* it, so the line is its right edge.
pub fn drop_marker(cells: &[Rect], from: usize, over: usize, s: f32) -> Option<[Pos2; 2]>;
```

## Tests that make it safe

- **`tests/rack.rs`** — `move_device` reorders and leaves every number, name, scheme and route on its own machine (compared
  through `persist::rack_to_saved` before and after); the selection stays on the device it was showing, wherever that device now
  sits; an index that is not there answers false and changes nothing; the bus is republished in the new order; a reordered rack
  saved with `persist::rack_to_saved` and reopened with `Rack::from_saved` comes back in the new order — the proof that the file
  needs no change.
- **`tests/devices_live.rs`** (extended) — a drag from the third cell to the first asks
  `MoveDevice { number: 3, to: 0 }`; a press and release on one cell is still `Select`; a drag released where it started asks
  nothing; the drag helper's third frame leaves `strip_drag` at `Some(StripDrag { number: 2, over: 0 })` before the release, so
  the field is proven to carry the pressed cell's **number** and the live destination; `MUTE` and the caret still answer their
  own clicks during a drag anywhere else.
- **`src/ui/strip.rs`** (unit) — `drop_marker` answers `None` when the drag changes nothing, the target cell's left edge moving
  forward and its right edge moving back; and one live frame read back from the paint (`tests/devices_live.rs`): with
  `panel.strip_drag` set, the frame carries a `Shape::LineSegment` in the accent colour at `2.0 * s` inside the destination the
  helper named.
- **`./docs/guide/check.sh`** — the pinned words below.

## Tasks

### Task 1 — the rack can reorder a machine

**Files:** modify `rust/crates/acid-app/src/device.rs` (`Rack::move_device`); test `rust/crates/acid-app/tests/rack.rs`.

**Interfaces:** produces `Rack::move_device(from: usize, to: usize) -> bool`; consumes `publish`, `persist::rack_to_saved`,
`Rack::from_saved`.

- [ ] **Step 1** Write the failing tests above, driven from `three_devices()` (names `FIRST`, `SECOND`, `THIRD`, numbers 1–3:
      a move of `2 → 0` gives `THIRD, FIRST, SECOND` and numbers `3, 1, 2`).
- [ ] **Step 2** Run `cargo test -p acid-app --test rack` and watch them fail (`no method move_device`).
- [ ] **Step 3** Implement `move_device`; `add`, `remove` and `select` are untouched.
- [ ] **Step 4** Run `cargo test -p acid-app --test rack`, then the workspace.
- [ ] **Step 5** Gates and commit — `-m "feat(rack): a device can be moved to a new slot"`.

### Task 2 — the drag, and `main`'s arm

**Files:** modify `rust/crates/acid-app/src/ui/strip.rs` (`StripDrag`, the cell's sense, the drag bookkeeping),
`rust/crates/acid-app/src/ui/mod.rs` (`PanelState::strip_drag`), `rust/crates/acid-app/src/device.rs` (`Request::MoveDevice`),
`rust/crates/acid-app/src/main.rs` (the arm); test `rust/crates/acid-app/tests/devices_live.rs`.

**Interfaces:** produces `strip::StripDrag`, `PanelState::strip_drag`, `Request::MoveDevice { number: usize, to: usize }`;
consumes Task 1's `move_device`, `pattern_swap::switched`, `pattern_swap::follow`.

- [ ] **Step 1** Write the failing live tests. The drag helper is four frames — move to the cell, press, move to the target,
      release — because egui decides "drag" by movement, so a press and release in place is a click and not a drag.
- [ ] **Step 2** Run them and watch them fail (`no field strip_drag`, `no variant MoveDevice`).
- [ ] **Step 3** Implement the gesture, the field, the request variant and `main`'s arm as the design says.
- [ ] **Step 4** Run the test file, `tests/devices_live.rs` and `tests/device_card_live.rs` (the cell's id gained a sense and
      the caret and `MUTE` sit inside it), then the workspace.
- [ ] **Step 5** Gates and commit — `-m "feat(panel): a cell can be dragged to a new slot"`.

### Task 3 — the lifted stroke and the marker

**Files:** modify `rust/crates/acid-app/src/ui/strip.rs` (`drop_marker`, the two paint strokes); test `rust/crates/acid-app/src/ui/strip.rs`
(unit) and `rust/crates/acid-app/tests/devices_live.rs` (one frame read back).

**Interfaces:** produces `strip::drop_marker(cells: &[Rect], from: usize, over: usize, s: f32) -> Option<[Pos2; 2]>`; consumes
`PanelState::strip_drag` from Task 2. `from` is the dragged device's cell index **this frame**, found by its number, because the
cell the drag started on may no longer be at that index.

- [ ] **Step 1** Write the failing unit test for `drop_marker` and the failing live assertion that a frame with `strip_drag` set
      paints the marker line.
- [ ] **Step 2** Run them and watch them fail (no function; no segment).
- [ ] **Step 3** Implement `drop_marker` and the two strokes, both from the cell's own palette.
- [ ] **Step 4** Run `cargo test -p acid-app`, then the workspace.
- [ ] **Step 5** Gates and commit — `-m "feat(strip): the dragged cell lifts, and a line says where it lands"`.

### Task 4 — the book and the pin

**Files:** modify `docs/guide/src/18-a-rack-of-devices.md`, `docs/guide/src/20-reference.md`, `docs/guide/check.sh`.

- [ ] **Step 1** Page 18 says the gesture: drag a cell to move that machine, the panel follows it, and the next save writes the
      strip in its new order. Page 20's *Keys and gestures* gains an **On a strip cell** table — click, `M`, drag — beside the
      step key's and the knob's.
- [ ] **Step 2** Pin `'drag a cell'` and `'moves it in the rack'` in `check.sh`.
- [ ] **Step 3** No new picture, and the reason goes in `## Progress`: a drag is a held gesture, the guide's capture recipe parks
      the pointer before a grab, and `strip.png` is a crop of two resting cells — a still cannot show a gesture whose whole
      content is the pointer's path.
- [ ] **Step 4** `./docs/guide/check.sh` → `guide: ok`; gates; commit — `-m "docs: a cell can be dragged to a new slot"`.

## Non-goals

- A keyboard reorder. `Ctrl+1..4` selects; nothing moves a device without a pointer.
- A drag between windows, racks or sessions; a drag that adds or removes a machine (the picker and `REMOVE` are those).
- A grip, a handle or any glyph on the cell; a drop animation; an undo.
- Renumbering, renaming, or re-writing the save file's shape: a reorder is the `devices` list in a new order and nothing else.
- Dragging a cell out of the strip to delete it.

## Review focus

1. **One interaction per cell.** The id is unchanged, so the drag, the click, `MUTE` and the caret all still resolve; `MUTE`
   and the caret stay click-only and are registered after the cell, so pressing them never starts a drag.
2. **The number, not the index.** `strip_drag` and `Request::MoveDevice` carry the device's number; a release whose number has
   gone moves nothing at all — no notice, no state change, and the panel stays where it is. The panel's half is a test that the
   release carries a **number** and a `to`; `main`'s drop of a vanished number is a binary no test can construct, exactly as
   round 04's request arms are, and the plan's Progress records that.
3. **The selection follows the machine.** Dragging the third cell to the front leaves that machine on the panel; a drag of a
   machine that was *not* on the panel brings it there, and `bank_file` is spent only when the panel arrives at a different
   device (one function, `pattern_swap::switched`).
4. **The file needs no change.** No `SAVE_VERSION` bump and no new field; a reorder round-trips through `persist::rack_to_saved`
   and `Rack::from_saved`, which is the cheapest proof that strip order is all a save reads.
5. **A drag that lands nowhere.** Released on its own cell, before entering any cell, or after a removal took the machine: no
   request, no notice, no `dirty`, nothing republished.

## Progress

- **Task 1 — the rack can reorder a machine.** `Rack::move_device(from, to) -> bool`: out of range is `false` and changes
  nothing, a move onto the slot it already sits in is `true` and changes nothing, and the selection is kept by **number** so the
  panel stays on the machine it was showing. `tests/rack.rs`: 37 pass, five of them new — the reorder leaves every number, name,
  colour and route on its machine (compared through `rack_to_saved`, device for device), the selection follows its device, the
  bus is republished in the new order, the refusal and the no-op leave the rack as it was, and a reordered rack saves and reopens
  in its new order. Workspace 1058 pass; clippy `-D warnings`, `fmt --check` green. Ruling: a same-slot move answers `true`
  ("done, not refused") rather than `false` — the doc names out-of-range as the only refusal, and `main`'s arm is what skips the
  request for a drag that lands where it started. Cost if wrong: a caller that treats `true` as "the order changed" would
  republish and mark the panel dirty for nothing; `main`'s arm compares the indices first.
- **Task 2 — the drag, and `main`'s arm.** `strip::StripDrag { number, over }`, `PanelState::strip_drag`, the cell's
  `Sense::click_and_drag()` on its existing id, `Request::MoveDevice { number, to }`, and `main`'s arm (find the number, ignore a
  reorder that changes nothing, `move_device`, select the moved machine, `follow` or `switched` by whether the panel moved device,
  `dirty`). `tests/devices_live.rs`: 13 pass, four new — a drag from the third cell to the front asks `MoveDevice { number: 3,
  to: 0 }`, the drag reads `StripDrag { number: 2, over: 0 }` while it is up, a press without movement is still `Select`, a
  move-away-and-back asks nothing, and a drag from `MUTE` or the caret moves nothing. Workspace 1062 pass, clippy, `fmt` green.
  Three rulings, each found by a test failing:
  (a) **egui hands a drag to any widget under the pointer with a drag sense**, so a press on `MUTE` or the caret would have
  carried the machine; the cell now asks `on_a_key(cell, selected, press_origin)`, one predicate beside the two rects it is about.
  Cost if wrong: a drag that begins exactly on a key's boundary is ignored (no move) rather than moving the machine.
  (b) the drag's **slot** is read from the pointer on the start frame (the pointer has already moved by then) while the key
  question is read from `press_origin`; reading one for the other was the first failing test.
  (c) a press and release in one place is a **click**, not a drag that lands where it started — `dragged()` never fires — so the
  "lands where it started" test moves away and comes back.
- **Task 3 — the lifted stroke and the marker.** `strip::drop_marker(cells, from, over, s) -> Option<[Pos2; 2]>` — the near edge
  of the cell the machine is over (left moving forward, right moving back), `None` when the drag changes nothing or names a slot
  that is not there — and two strokes in `paint`, both in the colours of the cells they are about. `src/ui/strip.rs` unit tests:
  `a_drop_marker_names_the_edge_the_machine_would_land_on` (swapping the two edges makes it fail: *"it lands before the cell it
  is over, left 316.0, right 16.0"*) and `the_cells_own_keys_hold_their_own_presses`. `tests/devices_live.rs` gained
  `a_drag_paints_a_marker_where_the_machine_would_land`, which reads the frame's `LineSegment`s back and matches the helper's
  endpoints, the landing cell's accent and `2.0 * s` — drawing it at `1.0 * s` makes it fail. Workspace 1065 pass, clippy,
  `fmt` green.
- **Task 4 — the book and the pin.** Page 18 gains *"To reorder, drag a cell"*: press, drag, let go; the panel follows that
  machine, the next save writes the new order, nothing is renumbered, a drag from `M` or the caret is that key's, and letting go
  where you started asks nothing. Page 20's gestures gain an **On a strip cell** table — click, click `M`, drag. `check.sh` pins
  `drag a cell` and `moves it in the rack`. No new picture: a drag is a held gesture, and a still of a pointer path says nothing
  the words do not; `strip.png` stays a crop of two resting cells. `./docs/guide/check.sh` → `guide: ok`; workspace 1065 pass,
  clippy `-D warnings`, `fmt --check`.

### Branch review — a subagent that wrote none of it

It read the five-commit diff against this plan, the spec's *Drag to reorder* and `AGENTS.md`. Verdict **No, with fixes**: one
Critical, one Important, ten Minor; seven "declined to judge" lines, each coherent with a ruling here. What was done:

- **Critical — the drag reached the rack behind an open card.** egui resolves a press to the modal shield for the *click* but
  hands the *drag* to the only drag-sensing widget under the pointer, which is the cell. With the device card up, a press-and-move
  over the dimmed strip asked `MoveDevice` — and the card is keyed by an index a reorder changes under it, so `REMOVE`, `RENAME`
  and `DUPLICATE` could then act on a machine the card was not describing. Fixed: the drag start and every drag frame are gated on
  `!state.a_card_is_up()`, the panel's existing spelling of "the face is covered", and a card opening mid-drag ends the gesture.
  Test `devices_live::a_drag_behind_an_open_card_moves_nothing` (RED before the gate: it asked `MoveDevice { number: 2, to: 0 }`).
- **Important — `main`'s arm was a quarter-copied `Select` arm.** It forgot `pending_pattern = None`, so a pattern a controller
  asked for on the machine dragged *away from* would be flushed into the machine dragged *to*; and on the no-switch half it called
  `follow`, which clears the pattern selection, resets `pattern_id` and disarms `CLEAR?` — side effects a reorder of the machine
  already showing does not want. Fixed with one `fn switched_device()` (`pattern_swap::switched` + `pending_pattern = None`), now
  the arrival for `Select`, `Add`, `Duplicate` and `MoveDevice`; the no-switch half touches nothing on the panel. That also deletes
  the fourth hand-copied version of the rule.
- **Minors fixed:** `on_a_key` now names the registration it must track (the caret is drawn only on the selected cell); `Rack::publish`'s
  doc gained "or moving"; page 20's strip summary sentence gained the drag; the phase overview's round-05 bullet and its `State:`
  line now read done; a no-op `+ egui::vec2(0.0, 0.0)` left in a unit test is gone.
- **Minors deferred (not this round's):** the cell's hover tip still describes only the click (`TIPS[25]`) — a sentence the player
  may want to word; `drop_marker`'s `3 * s` overhang is not pinned, because every test runs at `s == 1.0`; Escape mid-drag commits
  the move rather than aborting it (egui turns the Escape into `drag_stopped`, and the guide promises nothing either way); the
  knob drags that reach behind a card are the same mechanism, pre-existing, invisible and self-correcting.
- **What is deferred and untested, said plainly:** `main`'s arm is still a binary no test can construct. What it does with a
  vanished number, `dirty`, and "the panel follows the machine" are pinned at the rack and panel seams (`tests/rack.rs`,
  `tests/devices_live.rs`), not at `main`'s. That is the same structural limit round 04 recorded.
