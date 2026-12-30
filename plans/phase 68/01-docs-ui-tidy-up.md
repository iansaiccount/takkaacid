# Phase 68 — Documentation and UI tidy-up Implementation Plan

**Goal:** Rename and explain the three views (**device view**, **mix view**, **timeline view**), make the bottom view
key read `TIMELINE`/`DEVICE` with a `Shift+Q` toggle and matching tooltip, theme the timeline lane arm keys with their
device scheme, give every timeline-view button a `Ctrl`-letter shortcut that underlines while `Ctrl` is held, and add a
three-view summary plus a glossary to the book.

**Architecture:** `ui::bottom_row` labels `Action::Song` from the current view and draws a state-specific tooltip;
`ui::actions::timeline` toggles timeline/device views; `ui::shortcuts::LETTER_SHORTCUTS` carries the new `Shift+Q` and
`Ctrl` timeline chords, and `ui::dispatch` routes them into `ui::timeline` press helpers shared with the buttons;
`ui::timeline` passes each lane's own palette to its arm `icon_key`s. Docs gain `39-the-three-views.md` near the start
and `40-glossary.md` at the end, with older "song view/timeline" wording updated to "timeline view".

**Tech Stack:** Rust, egui/eframe (`acid-app`), cargo nextest, mdBook guide.

## Global Constraints

- Panel stays 980 × 670 design px and scales with the band/area unit.
- No change to the save file / `SAVE_VERSION`, MIDI mappings, learn targets, arrangement model, undo stacks or audio path.
- No new controls, fonts/glyphs, layout geometry or screenshot retakes.
- No `_` arm on catalogue enums; no new `pub fn` without a caller (tests count); one catalogue per control.
- Timeline view `Ctrl` shortcuts are claimed only while the timeline view is open; `Shift+Q` and the existing shift
  shortcuts work as before. Holding `Ctrl` must not light a `Shift` letter (and vice versa).
- Gates: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` from the root.

## Review Focus

- **Lane arms match their device:** lane 2's note and automation arm key faces use `FestivalCitrus`'s `key_face` and
  ink while lane 1 keeps `Black`; no other face changes.
- **The view key says what it does:** bottom action row reads `TIMELINE` outside the timeline view and `DEVICE` while
  it is open; clicking toggles without leaving the timeline open over a bar editor; `Shift+Q` does the same; the
  tooltip title and sentence follow the state and name the shortcut.
- **Timeline Ctrl chords:** every top header key and every bottom clip-band key has a unique `Ctrl` letter from
  `LETTER_SHORTCUTS`; pressing it performs the same state change/request as its button; holding `Ctrl` underlines the
  letter (appended where the caption lacks it) and releasing restores the legend; device-view and mix-view keys are
  unaffected.
- **The book:** a near-start page explains the three views; a glossary defines the terms with links; pages no longer
  call the timeline the "song timeline"/"song view"; `./docs/guide/check.sh` pins the new names.

---

### Task 1: Lane arm keys wear their lane's theme

**Files:**
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`

**Interfaces:**
- Consumes: `theme::palette(lane.scheme)` already used for the lane name chip.
- Produces: both lane arm `controls::icon_key` calls take `&lp` instead of the face palette `p`.

- [x] **Step 1: Write the failing test**

In `tests/timeline_live.rs` extend/add a test with a second device on `Scheme::FestivalCitrus`: paint a frame and assert
the note and auto arm rects of lane 2 contain a filled rect in `palette(FestivalCitrus).key_face` while lane 1's arm
rects use `palette(Black).key_face`.

- [x] **Step 2: Run the failing test**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live lane_arms_wear_their_own_device_theme`
Expected: FAIL — arm keys paint with the face palette.

- [x] **Step 3: Pass the lane palette to both arm icon keys**

In `timeline::draw`'s lane loop, change the two `super::controls::icon_key(..., p)` calls to pass `&lp`.

- [x] **Step 4: Run the tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test timeline_live` then the workspace gates.

---

### Task 2: The three view names, the bottom view toggle and `Shift+Q`

**Files:**
- Modify: `rust/crates/acid-app/src/ui/bottom_row.rs`
- Modify: `rust/crates/acid-app/src/ui/actions.rs`
- Modify: `rust/crates/acid-app/src/ui/shortcuts.rs`
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/transport_live.rs`
- Test: `rust/crates/acid-app/tests/shortcuts_live.rs`

**Interfaces:**
- Consumes: `PanelState::timeline`, `bottom_row::{Action, ALL}`, `actions::timeline`, `shortcuts::LETTER_SHORTCUTS`.
- Produces:
  - `bottom_row::label(Action::Song) == "TIMELINE"`; `bottom_row::label_in_view(Action::Song, timeline)` returns
    `"DEVICE"` when `timeline` is true and `"TIMELINE"` otherwise.
  - `bottom_row::draw` uses the state-dependent label and `switch_key_tip` with a state-dependent `Tip` (`SONG` ->
    `TIMELINE`/`DEVICE`, "opens timeline view"/"returns to device view", shortcut `shift+Q: toggle the timeline view`).
  - `actions::timeline` when a bar editor is open closes it and returns to timeline; otherwise toggles `timeline` off
    when open or on (closing `mixer`/`roll`) when closed.
  - `Shortcut::Timeline` on `Shift+Q`, mapped by a new `LetterShortcut` on `Control::Timeline` (`letter: 'Q'`), handled
    in `dispatch` through `actions::timeline` and refused behind cards/learn like `Mix`.
  - `Control::Timeline` tip renamed to `TIMELINE`; dynamic tip helper stays in `bottom_row`.

- [x] **Step 1: Write the failing tests**

Cover: `TIMELINE` painted in the bottom cell on the device view, `DEVICE` painted while `panel.timeline` is true;
clicking it toggles both ways; `Shift+Q` toggles timeline view and is refused behind a card; hovering the view key in
both states yields a tooltip naming the opposite view and `shift+Q`.

- [x] **Step 2: Implement the label, toggle and shortcut**

Update `bottom_row`, `actions::timeline`, `shortcuts.rs` (`Shortcut::Timeline`, `tape_key`, `apply`, `LETTER_SHORTCUTS`
entry, tests), `dispatch` (`Shift+Q` guard/handler), and `tips` (`Control::Timeline`). Keep `Action::Song` variant
name for API stability; only its label changes. Add `Shortcut::Timeline` to the face/navigation refusal list.

- [x] **Step 3: Run the tests and gates**

Run targeted tests then workspace gates.

---

### Task 3: Timeline-view `Ctrl` shortcuts and held-`Ctrl` underline

**Files:**
- Modify: `rust/crates/acid-app/src/ui/shortcuts.rs`
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs`
- Modify: `rust/crates/acid-app/src/ui/timeline.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs`
- Test: `rust/crates/acid-app/tests/timeline_live.rs`
- Test: `rust/crates/acid-app/tests/shortcuts_live.rs`
- Test: `rust/crates/acid-app/src/ui/shortcuts.rs` (unit tests)

**Interfaces:**
- Consumes: existing `switch_key`/held_label mnemonic reveal, `LETTER_SHORTCUTS`, `PanelState::timeline_request`.
- Produces:
  - New `Shortcut` variants: `TimelineSource`, `TimelineLoop`, `RecordClip`, `RecordSong`, `RecordMode`,
    `TimelineEdit`, `TimelineSnap`, `TimelineAutoMode`, `TimelineLane`, `TimelineClipEnv`, `TimelineUndoEdit`,
    `TimelineSplit`, `TimelineDuplicate`, `TimelineMakeUnique`, `TimelineCapture`, `TimelinePlace`, `TimelineDelete`;
    `UndoRecord` gains `Ctrl+U` in the table (Ctrl+Backspace stays).
  - `LETTER_SHORTCUTS` Ctrl entries (unique letters): source `P`, loop `L`, clip target `I`, song target `O`, mode `R`,
    undo rec `U`, edit `E`, snap `N`, auto mode `H`, lane `A`, clip env `J`, undo edit `Z`, split `T`, dup `D`,
    make unique `M`, capture `K`, place `G`, delete `B`.
  - `Shortcut::needs_timeline()` returns true for every timeline-view chord; `dispatch::is_panel_key_at` claims them
    only when `timeline` is true; `dispatch::handle` returns `Handled::Refused` behind cards/learn and applies them
    through shared `timeline::press_*` functions used by both buttons and shortcuts.
  - Hover tips for each timeline control name its Ctrl chord.

- [x] **Step 1: Add the shared timeline press helpers**

Extract button effects in `timeline.rs` into `pub(super) fn press_source/press_loop/press_clip_target/...` matching
the existing click handlers exactly (including edit/selection guards and `undo_available`). Have `timeline::draw`
click branches call them so buttons and shortcuts cannot drift.

- [x] **Step 2: Add the Ctrl table entries, dispatch and tooltips**

Add the `Shortcut` variants, exhaustive arms in `tape_key`/`apply`/`needs_timeline`, the 18 `LetterShortcut` Ctrl
entries, `Shortcut` arms in `dispatch::handle`, and tooltip shortcut lines. Ensure `Ctrl+Z` claimed only in timeline
views so the roll and step faces keep theirs.

- [x] **Step 3: Write and run tests**

Tests: in `timeline_live.rs`, drive each top and bottom control shortcut through `dispatch::handle` and assert the
same request/state change as a click; in `shortcuts_live.rs`, open the timeline view with a populated rack, hold `Ctrl`
and assert each letter underlines in its key (including appended letters for `ENV`, `UNDO`, `CAPTURE`, `PLACE`,
`DELETE`), release returns the legend, and device/mix views are untouched. Update the Ctrl table unit test for the new
entries.

- [x] **Step 4: Run the gates**

Run targeted tests then `cargo nextest run --workspace`, clippy, fmt.

---

### Task 4: Guide — three-view summary, timeline-view naming, glossary

**Files:**
- Create: `docs/guide/src/39-the-three-views.md`
- Create: `docs/guide/src/40-glossary.md`
- Modify: `docs/guide/src/SUMMARY.md`
- Modify: `docs/guide/src/01-what-it-is.md`
- Modify: `docs/guide/src/04-the-face.md`
- Modify: `docs/guide/src/15-keyboard.md`
- Modify: `docs/guide/src/20-reference.md`
- Modify: `docs/guide/src/30-song-and-timeline.md`
- Modify: `docs/guide/src/10-performance-row.md`
- Modify: `docs/guide/src/36-the-chopper.md`
- Modify: `docs/guide/check.sh`

**Interfaces:**
- Consumes: the new UI names (`device view`, `mix view`, `timeline view`), `TIMELINE`/`DEVICE` bottom key, `Shift+Q`
  and the Ctrl timeline chord table.
- Produces: the near-start summary page, the glossary page, updated cross-links and pinned facts.

- [x] **Step 1: Add the summary page and glossary**

`39-the-three-views.md` near the start of `SUMMARY.md` explains how the panel looks (strip, top strip, face, action
row) and the three main views: device view (the selected machine's face), mix view (`MIX`), timeline view
(`TIMELINE`, `DEVICE` back, `Shift+Q` toggle). `40-glossary.md` under Reference defines the terms used across the book
with brief paragraphs and `[page](NN-page.md)` links.

- [x] **Step 2: Rename the view in the guide and document the keys**

Replace "song timeline"/"song view"/"Song face" wording with "timeline view" where it names the view; update the
`SONG` bottom-key references to `TIMELINE`/`DEVICE`; update `15-keyboard.md` and `20-reference.md` shortcut tables with
`Shift+Q` and the Ctrl timeline chords; note held-Ctrl underlines.

- [x] **Step 3: Pin facts and check**

Add pinned facts for the three view names and the `TIMELINE`/`DEVICE` key to `docs/guide/check.sh`. Run
`./docs/guide/check.sh` — must print `guide: ok`.

- [x] **Step 4: Run all gates**

`cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`; then `./docs/guide/check.sh`.

---

## Non-goals

- No new views, controls, themes, fonts, glyphs or layout geometry; screenshots are retaken only where the renamed view key or themed lane arm keys made them stale.
- No change to arrangement, recording, automation, undo, save format, MIDI or audio behaviour.
- No rename of the `Action::Song` Rust variant or the `30-song-and-timeline.md` filename; only user-visible labels,
  prose and link text move.

## Progress

- [x] Task 1 — lane arm keys wear their lane's theme. `timeline::draw` passes each lane's `lp` to both arm `icon_key` calls; `lane_arms_wear_their_own_device_theme` in `timeline_live.rs` proves lane 1 Black and lane 2 FestivalCitrus key faces.
- [x] Task 2 — view names, bottom view toggle, tooltip and `Shift+Q`. `bottom_row::label_in_view` gives `TIMELINE`/`DEVICE`, the tooltip follows the state and names `shift+Q`, `Shortcut::Timeline` handles `Shift+Q`; `the_bottom_view_key_names_the_other_view_and_shift_q_toggles` covers both labels, tooltips, click toggle and card refusal.
- [x] Task 3 — timeline-view `Ctrl` shortcuts and held-`Ctrl` underline. `timeline::press_*` helpers back both buttons and all 18 `Ctrl` chords; `timeline_control_ctrl_shortcuts_match_their_buttons` checks every request/state change and non-timeline refusal; `holding_ctrl_reveals_each_timeline_views_shortcut_letter` checks every underline and release in `shortcuts_live.rs`.
- [x] Task 4 — three-view summary, timeline-view naming and glossary in the guide. Added `39-the-three-views.md` and `40-glossary.md`, renamed the timeline view across the book, documented `Shift+Q` and the Ctrl chords, and pinned the facts in `docs/guide/check.sh`; the old view wording is guarded out.
- Gates after implementation: `cargo nextest run --workspace` (3167 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`).
- Screenshots retaken 2026-12-30 on fresh `Xvfb :91` sessions with fresh `/tmp/takka-guide-68-*` data dirs: all 33 full-panel images showing the old `SONG` bottom key or the timeline arm keys, plus `switches.png`; `img/README.md` records the phase-68 session. The current machine reports one `Midi Through` port, so `device-card.png` and `theme-list.png` show the one-port card (twelve visible theme rows), recorded in `img/README.md`.
