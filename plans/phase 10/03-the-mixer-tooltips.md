# The mixer's tooltips, and the strip that swallowed them

> **Status: planned.** Phase 10's round after the plan; the player reported it on 2026-12-09, after
> [`02-the-track-mixer-plan`](02-the-track-mixer-plan.md) was up as PR #28.

## What is wrong today

On the `MIX` face one tooltip shows wherever the pointer goes: **`DEVICE`** — "Click: that device on the panel…". The fader
and the master fader are the only controls whose own tips ever appear; `PAN`, `VERB`, `GLB`, `PRE`, `POST`, `MUTE` and the
strip's bare face all show `DEVICE`, so a player cannot find out what a send does or where the track send is taken.

Measured, not guessed (`tests/tmp_tips`, a throwaway probe run against `draw_panel` at the design size, and an instrumented
`tips::hover`):

| Pointer over | Tip painted | The control's own response |
|---|---|---|
| the fader | `MIX FADER` | hovered |
| the meter, or the strip's bare face | `DEVICE` | the **strip** is hovered — correct, it is the strip |
| `PAN`, `VERB`, `GLB`, `PRE`, `POST`, `MUTE` | `DEVICE` | the control **is** hovered — and its tip is refused |

### Why

`draw_strip` registers one widget over the **whole strip** (`ui.interact(rects.strip, .., Sense::click())`) so a click
anywhere on a strip selects that device, and then asks for a tip on it:

```rust
tips::hover(&response, state.help(), tips::Control::DeviceCell);
```

egui allows **one tooltip per layer**, and its rule for who may take it over is
`containers/tooltip.rs::should_show_tooltip`:

```rust
let is_other_tooltip_open = already_open_tooltip.is_some_and(|id| {
    id != response.id && !is_descendant_of(&widgets, response.id, already_open_tooltip)
});
```

A *child* may take the tooltip from the container it is inside of. Here the strip is not the controls' parent widget — the
controls are `ui.interact`s on the same `Ui`, so their `parent_id` is the `Ui`'s id, not the strip's. The strip's tip
therefore blocks every control inside it for as long as it is open, and it stays open while the pointer is anywhere inside
the strip (`response.rect.contains(pointer)` keeps it alive). The fader escapes only because hovering it directly *first*
opens its own tooltip before the strip's.

So this is not an egui defect and not a hit-testing defect: it is this app asking for a tooltip on a rectangle that
**contains** other controls, and asking before them.

## The design

**A tip belongs to a control, and a rect that contains controls is not one.** The strip keeps its click (select the device)
and loses its tip; the tip moves to the **name**, which is a rect with nothing else inside it — the same affordance the
strip band's cell has, and where a player already looks to see which machine a column is.

- `ui.interact(rects.strip, .., Sense::click())` — selects, **no tip**.
- `ui.interact(rects.name, .., Sense::click())` — selects too, and carries `tips::Control::DeviceCell`.

Two widgets, one request; a click on the name hits the name's widget (it is registered later and on top) and asks for the
same `Request::Select`, so the outcome does not depend on which of them took the click.

The name row is 16 design px tall (6…22 of the strip), which is a small target — and it stays exactly that. A rect grown
past what it names would be a lie about where a control is, and the fader starts at 30, so there is nothing to grow into
without touching the first control below. A player who wants to know which machine a column is hovers its name.

**No other face has this shape**: the reverb band's rows, the master's column, the switch row and the transport row all
register one widget per control and none of them contains another. The **strip band** does have the same shape — a cell
widget with a `DeviceCell` tip that contains its `M` key and its caret — and it is checked here: see the Progress. Fixing it
is a one-line move of the same kind if it is broken, and it is the same bug the player just met.

## The tests that make it safe

In `rust/crates/acid-app/tests/mixer_live.rs`, using `common::hover` at the design size (ruling T8d):

1. **`every_control_on_the_face_explains_itself_and_not_the_strip`** — for each of `PAN`, `VERB`, `GLB`, `PRE`, `POST`,
   `MUTE` and the fader, hover its centre and assert the painted tooltip is that control's own title (`MIX PAN`, `MIX SEND`,
   `MIX GLOBAL SEND`, `MIX PRE/POST`, `MIX MUTE`, `MIX FADER`) **and not** `DEVICE`. This is the test that was RED first.
2. **`a_strips_name_says_which_device_it_is`** — hovering the name paints `DEVICE`; the affordance is still there, one rect
   up.
3. **`every_control_on_the_reverb_band_explains_itself`** — `SIZE`, `DAMP`, `PRE-DELAY` and `ON` on both rows: the row's
   title. The band was not reported broken, and it must not become broken by the fix.
4. **`the_master_columns_fader_explains_itself`** — `MIX MASTER`.

A test helper `fn tip_at(ctx, panel, shared, at) -> Option<String>` in the mixer file, over `common::hover`, so the four
tests read as one sentence each. The tooltip's text is the first line of the painted string (`Tip::text` is
`title\nwhat`, with the key on the end), so the assertion is on the title — a title is what a player reads first.

Each of these is RED now, except 2 and 4.

## The tasks

1. Write the four tests; watch 1 and 3 fail.
2. Move the tip: strip = select only; name = select + `DeviceCell` tip. Run 1–4.
3. Check the strip band's cell (`ui/strip.rs`): does hovering its `M` key or its caret show `DEVICE` instead of `MUTE` /
   `DEVICE CARD`? If it does, move that tip the same way (cell keeps the click; the caret and the `M` have their own
   widgets already) and add the test in `tests/*_live.rs` that was RED. Record it either way.
4. Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
   `./docs/guide/check.sh`.
5. The book: `24-the-mixer.md` says "Every control on this face explains itself on hover", which stays true; it gains one
   sentence saying the strip's **name** is what names the machine. No screenshot changes — no pixel moves.
6. Close the plan in `## Progress`: the two rulings (a rect that contains controls carries no tip; the name carries it), and
   what the strip band turned out to be.

## Non-goals

- **Not an egui workaround.** No `Memory::set_tooltip_id` pokes, no "show the child's tooltip last" ordering tricks: the rule
  is that a tip belongs to the control it names, and the fix is where the tip is asked for.
- **No new tips.** The catalogue already explains all fourteen controls; nothing is added or reworded.
- **No face change.** No rect moves, so no picture is retaken and no check.sh fact changes.
- **Not the strip band's redesign.** If its cell has the same bug, its tip moves the same way and nothing else about it does.

## Progress

- **The diagnosis, measured.** A throwaway probe (`tests/tmp_tips`, deleted) drove `draw_panel` at the design size and
  printed the painted tooltip at each control; an instrumented `tips::hover` printed `hovered`/`contains_pointer` per
  control per frame. Over `PAN` the knob was `hovered=true` and the tip painted was still `DEVICE`. egui's own rule is
  `containers/tooltip.rs::should_show_tooltip`: one tooltip per layer, and a widget may only take it over from one it is a
  **descendant** of. The strip's widget is not the controls' parent — they are all `ui.interact`s on one `Ui` — so the
  strip's tip blocked all of them, and it stayed open while the pointer was anywhere on the strip
  (`response.rect.contains(pointer)`). This is not an egui bug and not a hit-test bug.
- **The fix, both faces.** The whole-strip widget keeps its click and loses its tip; the **name** carries `DEVICE` and
  selects on click. Same on the strip band's cell, which had the same shape and the same defect — `strip.rs`'s cell covers
  its `M` key and its caret, so hovering `M` said `DEVICE`. The caret and `M` now explain themselves.
  **Ruling:** a rect that contains other controls carries no tip. Cost if wrong: the bare face of a strip and of a strip
  cell now say nothing on hover — the words are one rect up, on the name, which is where a player reads which machine a
  column is.
- **Tests, RED first.** `tests/mixer_live.rs`: `every_control_on_a_strip_explains_itself` (fader, `PAN`, `VERB`, `GLB`,
  `PRE`, `POST`, `MUTE` — RED: "the fader must explain itself, and says DEVICE…"), `a_strips_name_says_which_device_it_is`,
  `every_control_on_the_reverb_band_explains_itself`, `the_master_columns_fader_explains_itself`.
  `tests/devices_live.rs`: `a_cells_keys_explain_themselves_after_the_pointer_crossed_the_cell` (RED on `M`),
  `a_cells_name_explains_the_cell`.
  **The first version of the mixer test passed on the broken code** — it hovered the control directly, which opens that
  control's tip before the strip's. The helper now crosses the strip's blank face first (`tip_at`'s doc says why), which is
  what a hand does and what the player reported. Recorded because a test that passes on the bug is worse than no test.
- **No picture moved**, so no image was retaken and `check.sh`'s facts are unchanged; page 24 gains "hovering it says what a
  strip is" on the name, and page 18 a sentence on the cell's name, `M` and caret explaining themselves.
- **Gates:** `cargo test --workspace` 86 binaries green, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo
  fmt --check`, `./docs/guide/check.sh` ok.
