# Plan 08 — the strip cell's tip says it drags

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:executing-plans`, one commit, and a subagent review of the branch
> at the pull request (`AGENTS.md`).

**Goal:** the hover help on a strip cell describes both things the cell now does. Round 05 taught the cell a drag and left the
tip describing only the click; the review recorded it as the one deferred minor that is a word the player reads, and the
player ruled the wording on 2026-12-08.

## What is wrong today

A strip cell has done two jobs since round 05: a click puts that device on the panel, and a drag moves it to another slot. Its
help still says one:

```rust
// ui/tips.rs, TIPS[25] — Control::DeviceCell
Tip {
    title: "DEVICE",
    what: "Puts that device on the panel: its knobs, its pattern and the step you were editing.",
    shortcut: Some("ctrl + 1..4: the same, from the keyboard"),
}
```

Round 06's premise is that every control explains itself, and this cell explains half of itself. Page 20 of the guide has had
the drag in its gesture table since round 05, so the book and the tip disagree — in the direction the book is right.

## The design

The player's wording, their third option: **name both jobs up front**, so a reader sees two verbs and does not have to reach the
end of a sentence that promised one.

```rust
Tip {
    title: "DEVICE",
    what: "Click: that device on the panel, with its knobs, its pattern and the step you were editing. \
           Drag: move it to another slot in the rack.",
    shortcut: Some("ctrl + 1..4: the same, from the keyboard"),
}
```

The `shortcut` line stays: `ctrl + 1..4` and the click are the same job, and the drag has no key, so a shortcut naming a drag
would be the invented key `tips.rs`'s own module doc refuses.

The house style is untouched — prose, ASCII, one line per job — and the entry grows from 88 to 134 characters, inside the
table's range (median 74, longest 175).

## Tests that make it safe

- **`src/ui/tips.rs` (unit) — `the_strip_cell_says_both_things_it_does`.** The `DEVICE` tip names the click and the drag, and
  keeps `ctrl + 1..4` as its shortcut. **Fails today**: there is no `Drag` in the text.
- The existing `every_control_says_what_it_does_in_ascii` and `the_titles_are_distinct_so_two_controls_cannot_be_confused`
  keep the new sentence honest for free (ASCII, three words or more, no title collision).
- **`./docs/guide/check.sh`** — page 20 already pins `drag a cell` and `moves it in the rack` from round 05, so no page moves.

## Tasks

### Task 1 — the cell's tip names the drag

**Files:** modify `rust/crates/acid-app/src/ui/tips.rs` (the `DEVICE` tip, and its unit test).

**Interfaces:** consumes `Control::DeviceCell`, `TIPS[25]`; produces nothing new, and no signature moves.

- [ ] **Step 1** Write the failing unit test: the `DEVICE` tip contains `Click` and `Drag`, and its `shortcut` still names
      `ctrl + 1..4`.
- [ ] **Step 2** Run `cargo test -p acid-app --lib ui::tips` and watch it fail — the text today has neither word.
- [ ] **Step 3** Replace the `what` with the ruled wording.
- [ ] **Step 4** Run the tips unit tests, then the workspace.
- [ ] **Step 5** Gates and commit — `-m "docs(panel): a strip cell's help says it drags as well as clicks"`.

## Non-goals

- **`MUTE`'s and the caret's tips.** Both describe one job each, and both still do that one job.
- **A picture.** The tip is a hover, and the guide's capture recipe parks the pointer before a grab; a still cannot show a
  tooltip whose content is the sentence.
- **A `Drag` marker on the cell itself.** The round-05 plan's own non-goal — a grip or a handle is not this round either.
- **The other two deferred minors from round 05** (`drop_marker`'s `3 * s` overhang unpinned; Escape mid-drag committing the
  move). Both are recorded in plan 05's Progress with their reasons and neither is a word the player reads.

## Review focus

1. **One sentence, two verbs, no invented key.** The wording is the player's; the `shortcut` field must not gain a drag
   pseudo-key, and `Tip`'s module doc says why.
2. **The test fails on the old text.** A test asserting only "the tip is not empty" would pass before the change and prove
   nothing.
3. **Nothing else in the table moves.** `TIPS` is positional — `Control::ALL[25]` is `DeviceCell` — so the entry is edited in
   place, never inserted or reordered.
## Progress

- **Task 1 — the cell's tip names the drag.** `the_strip_cell_says_both_things_it_does` was written first and failed for the
  right reason — `the click is not named: Puts that device on the panel: its knobs, its pattern and the step you were editing.`
  — and the ruled wording turns it green: *"Click: that device on the panel, with its knobs, its pattern and the step you were
  editing. Drag: move it to another slot in the rack."* The entry grew from 88 to 134 characters, inside the table's range
  (median 74, longest 175). `ui::tips` 17 tests green, workspace 85 targets green, clippy `-D warnings`, `fmt --check`.
- **Nothing else in the table moved.** The entry was edited in place at its own index; the existing
  `the_table_matches_the_panel_order_and_holds_every_control_once` and `every_control_says_what_it_does_in_ascii` pin the
  order, the ASCII and the minimum length, and both pass unchanged.
- **No guide page and no picture.** Page 20's gesture table has carried `drag | move the machine to another slot; the panel
  follows it` since round 05, so the tip was the only place still describing half the cell. `./docs/guide/check.sh` → `guide: ok`.
- **Not this round's:** two `expect()` calls in `ui::tips`'s test module (`a_detail_lands_on_its_own_line_after_the_sentence`)
  are reported by the delta lint because the edit moved their line numbers. They are pre-existing test code, unrelated to this
  sentence, and a test asserting on an `Option` has no `?` to use.
- **The tip is pinned in the painted frame too, not only in the table.** `tips_live::the_strip_cell_says_it_drags_as_well_as_clicks`
  hovers the strip's first cell through five real frames and asserts the tooltip egui painted names both jobs. It was added in the
  branch-review pass: this round first pinned the sentence only in `ui::tips`'s unit test, and the review showed the reason for stopping
  there did not hold — `tests/common/mod.rs` already carries a hover helper, `layout::strip_cells` gives the rect, and round 06 pinned
  every card key's sentence the same way. Mutation-checked: with the old sentence the live test fails with
  `the click is not named: "DEVICE\nPuts that device on the panel: its knobs, its pattern and the step you were editing.\nctrl + 1..4: …"`,
  and what it fails on is the painted text, so the table and the face cannot drift apart.
- **The design's character count was wrong, not the entry:** this plan said 128 and the sentence is 134. Corrected in the design above;
  the table's range is median 74 and longest 175, so it still fits.
- **Branch review.** One reviewer read the diff with the two plans; verdict **Yes, with fixes**, and the only plan-08 finding was the
  missing live test recorded above. Nothing on the face, the table's order or `check.sh` moved.
