# Handover — phase 8 built: round 05 in review, and the ear check is the last thing

Written 2026-12-08, at the end of the session that finished round 04 (merged) and round 05 (in review). Read this, then
`plans/future/wishlist.md`, then the plan you are picking up. `AGENTS.md` outranks everything below.

## Where the branch stands

`main` is at **`c4caa4a`** — phase 8 round 04, squash-merged as **PR #20**, on top of `86e8821` (the handover, PR #19), `4a3c205`
(the grid-swap pin, #18), `fd334e1` (round 06, #17) and `a91a2f2` (round 03, #16).

One pull request is open against `main`:

- **PR #21 — phase 8 round 05, "drag to reorder devices".** Head `303bf15`, cut from `main` after #20 merged. Eight commits: the
  plan, one per task (four), the plan's Progress, the review's fixes, and one bookkeeping commit. **Gates: 1066 tests, clippy
  `-D warnings`, `fmt --check`, `guide: ok` — run on the tree.** Its branch review has been done: a subagent that wrote none of it
  found one
  **Critical** (the drag reached the rack behind an open card), one **Important** (`main`'s arrival arm was a quarter-copied
  `Select`), and ten Minor. Both blockers are fixed with tests, and every finding — fixed, deferred or declared untestable — is in
  the plan's `## Progress`. Nothing needs re-reviewing here: merge it.

Local branches: `main`, `phase-8-round-05` (tracks origin), `chore/handover-round-05` (this document) — and a pile of old phase
branches whose work is all in `main` (`phase-2` … `phase-7`, `phase-8-round-04`, `phase-8-round-06`, several `chore/…`); deleting
those is the player's word. Deleted this session, at the player's word: `origin/phase-7` and the local `phase-7` — its commits were
all in `main` through PR #14, so nothing was lost. `origin` now carries `main` and the round-05 branch only.

## What shipped since the last handover

**Round 04 — duplicate a device (merged, #20).** `Rack::duplicate` is the file's own description of a machine —
`saved_device_from` → `persist::distinct_name` → `saved_device_to_shared` — through one new `Rack::device_from_saved` that
`devices_for` now uses too, so a load, a recall and a copy cannot disagree about a field. `AddError::NoSuchDevice` sits beside
`AtCapacity`; a stale index moves nothing. The card's keys became **two rows** — `MUTE`/`REMOVE` above, `DUPLICATE` at the left
and `CLOSE` keeping the right end below — because a fourth key would overlap `CLOSE` at the card's narrowest. The copy carries the
source's **decoded kit table** through `adopt_kit`, the load path's seam, so it sounds like its source on the frame it lands and no
sample rate is involved; `main` re-decodes nothing. `tips::Control::DeviceDuplicate` is the catalogue's 67th entry, and
`device-card.png` was retaken for the two rows.

**Round 05 — drag to reorder devices (in #21).** `Rack::move_device(from, to) -> bool`: out of range is `false`, a move onto the
slot it already sits in is `true` and changes nothing, the selection is kept by device **number** (so a move that crosses the
panel's machine leaves it there), and the bus is republished in the new order. The cell keeps its index-keyed `device-cell-{index}`
id and gains `Sense::click_and_drag()`; `PanelState::strip_drag` carries the dragged device's **number** and the cell it is over;
the release asks `Request::MoveDevice { number, to }` and `main` resolves the number against the rack — a number that is gone moves
nothing. `strip::drop_marker` names the landing slot as a stroke at the near edge of the cell it is over, the dragged cell gets an
inset accent stroke, and a card being up is modal, so a drag behind one moves nothing. The file needs no change: `SavedState`'s
`devices` was already strip order, so there is no `SAVE_VERSION` bump and no new field.

## Things that will cost you time if you do not know them

- **egui hands a *drag* to any widget under the pointer that has a drag sense** — whatever is registered on top of it, and
  whatever modal shield covers it. Round 05 paid for that twice: a press on `MUTE` or the caret started a drag of the machine
  (`strip::on_a_key`, answered from the **press origin**), and a press over the dimmed strip behind an open card started one too
  (now gated on `a_card_is_up()`). Any new drag surface has to ask both. The knob drags behind a card are the same hole, still
  open, pre-existing and self-correcting — the review said so and the plan's Progress records it.
- **egui starts a drag on movement**, so on the frame `drag_started()` is true the pointer has already moved: `press_origin()` is
  the press and `interact_pos()` is where it is now. Round 05 reads one for each question, and its first failing test is what said
  so.
- **A press and release in one place is `clicked()`**, never a drag. A test for "a drag that lands where it started" has to move
  away and come back, or it is a test of the click.
- **The reference page (20) is a second list of a surface's keys and gestures**, and it has gone stale twice: round 04 added
  `DUPLICATE` and page 20 kept the old card list; round 05 taught the cell a drag and page 20's strip summary stopped at the click.
  A key or gesture that moves takes both pages and `check.sh` with it.
- **`main::switched_device` is the ONE way the panel arrives at another device** — `pattern_swap::switched` plus
  `pending_pattern = None`. `Select`, `Add`, `Duplicate` and the drag all call it; before round 05's review, four arms each
  carried their own copy and the fourth had already drifted (it forgot the held controller swap and called `follow` where nothing
  had changed). A fifth arm that arrives at a device calls it.
- **`pattern_swap::follow` is not free**: it clears the pattern selection, resets `pattern_id` and disarms an armed `CLEAR?`.
  Calling it when the panel has not changed device is a bug, not a no-op.
- **`task-done` wants the base as a full SHA** (a 8-character prefix is refused), and its ledger line quotes the *last*
  `test result` line, which belongs to a doc-test target — so it reads `0 passed`. The plan's `## Progress` has the real count.
- The capture recipe, `--midi-map`, the SIGPIPE trap (`cargo test --workspace | head` dies), the heredoc restrictions, the
  `gh pr edit` GraphQL failure and `pkill -f "Xvfb :86"` killing your own shell are unchanged from `handover-07-in-flight.md`'s
  list. That list is still true; use `pkill -x Xvfb`.
- **A PR needs one approving review** on this repository's ruleset before it can merge; you have admin, so `--admin` bypasses it,
  but the player's click is the intended path.
- The graph hook rebuilds on every commit. If you lean on `graphify query`, wait for it, and run `graphify update .` after edits.

## What is next, in order

1. **Merge PR #21.** Then `main` carries rounds 01–06, and every round of phase 8 is built.
2. **The ear check** — the one item no session has closed, because it is a listening judgement. `EAR_TESTING.md` has the table;
   the numbers below are what the demos render at, from `rust/earcheck/demos/` (git-ignored):
   ```
   Acid Jazz   13.74 s  peak 0.651  rms 0.2705  brightness 0.050
   Fast Acid   12.67 s  peak 0.504  rms 0.0700  brightness 0.101
   ```
   **Fast Acid sits about 11 dB below Acid Jazz.** A sparser 1/32 line with short notes is quieter by nature, so this may be
   right — but if it feels buried when you listen, levelling the demos is its own small round with a target loudness and a test,
   not a patch to a demo's bytes.
3. **`plans/future/wishlist.md`** — nothing in phase 8 is planned-but-unbuilt now, so the next round starts from the wishlist.
   Open phase 9 the way the earlier phases opened: a `00-` overview that says what the phase is and which plan to take next.
4. **The deferred minors**, each with its reason where it was recorded:
   - From rounds 04 and 05: `card_rect` is one key row short at exactly `ROOM_FOR_PORTS` (six) ports, pre-existing — closing it
     moves every card's centre and costs two retaken pictures; the `tips.rs` match arm order is cosmetic; `kit_wanted` is keyed by
     index and can go stale across a removal before the sample rate is known.
   - Round 05 only: the strip cell's hover tip (`TIPS[25]`) still describes only the click and not the drag; `drop_marker`'s
     `3 * s` overhang is unpinned because every test runs at `s == 1.0`; Escape mid-drag commits the move rather than aborting it
     (egui turns the Escape into a `drag_stopped`, and the guide promises nothing either way); the knob drags behind a card are the
     same hole as the one round 05 fixed.

## Still the player's

- **The ear check's judgement**, and with it whether Fast Acid should come up.
- **The strip cell's hover tip wording** — the one deferred minor that is a word the player reads, and round 06's premise is that
  every control explains itself.
- **Whether phase 9 is opened**, and from which wishlist entry.

## How to work (unchanged)

One task at a time, in plan order: write the failing test, run it, watch it fail, implement, run it, keep the plan's `## Progress`
current — the test that proved it and any ruling with what it costs if wrong — and commit with the gates green
(`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` when the book moves). The review is of the branch at the pull request, by a subagent that wrote none of it;
it reports, the executor fixes what it found and records it. Do not open a PR on the strength of the gates alone — round 05's
Critical was invisible to all four of them.
