# Phase 9 — the arrangement: a song that says what plays when

Phase 9 is the phase where **a song stops being one pattern repeated**. Today the rack plays whatever pattern each device has
selected, and the only thing that ever changes it is `pattern_swap`: one device advancing its own index within its own bank at the
bar line. A player who wants a tune writes one pattern and lives in it, or moves patterns by hand while it plays.

An **arrangement** is a sequence of sections over bars — each naming a bank and a pattern — so the rack plays a tune. The player
picked it, from `plans/future/wishlist.md`'s *The arrangement — a song that says what plays when*, which is also where the shape
is argued: the wishlist entry is the design's starting point, not its answer.

**State: the phase is opened and round 01 is not planned yet, because two questions in it are the player's.** No code has been
touched for this phase.

## What exists today, and what would have to move

Read before planning, so the next session does not re-derive it:

- **The only thing that changes a pattern is `ui::pattern_swap`.** `swap_now(playing, position, last_position, steps)` answers
  "may this take effect now" — not playing, or the bar is about to turn, or the clock has wrapped — and `main` calls it once a
  frame (line ~277) before `adopt`, which puts the bank's current pattern on the panel, the display, the engine's index and an
  armed `CLEAR`. `follow` is the same arrival without resetting the step. Any arrangement has to arrive through this seam or it
  becomes the fifth copy of the rule.
- **A device's pattern is its own.** `Device::bank` and `SharedState::pattern`; `PatternBank::current` is the index. The rack
  holds a `Vec<Device>` and one transport; a device's *bar* is the rack's bar (`timing.rs` computes `samples_per_step`; the clock
  is per device but they mirror one published step).
- **The clock does not sequence patterns over time.** `Clock::step_index`, `advance_by`, `steps_per_bar`; `Sequencer::start_at`
  is the seek. There is no notion of "section 3 begins at bar 17" anywhere, and nothing counts bars.
- **The file has no arrangement.** `persist::SavedState` is at `SAVE_VERSION` 14 and holds `bank`, `knobs`, `bpm`, `swing`,
  `devices`, `song`, `kit`, the `cc_map` and panel flags. An arrangement field is a `SAVE_VERSION` bump, and `tests/persist.rs`
  pins the bytes.
- **The face has no room and no vocabulary for one.** The tape deck's row is full, the step row is the editor, and the strip is
  the rack. Where a player writes a section list, and what it looks like, is the expensive part.

## The two questions round 01 needs answered first

**1. Is a section rack-wide, or does each device have its own lane?** The wishlist says "sections of N bars, each naming a bank
and a pattern", which reads rack-wide — every machine changes pattern together at the bar, and a song is a list of
`(bank, pattern, bars)`. The alternative is a lane per device, so the drums can take a different route through the same sections;
that is what a DAW does, and it is what "the whole song like a normal DAW" in the wishlist would mean if taken literally. The
first is a small, testable engine change and one list; the second is a matrix and a face that shows it. **The choice changes the
type, the file and the face**, which is why it is not mine.

**2. What does the player write it on?** A list on the device card (where the browser already lives), a strip along the bottom in
place of the step row when a switch is flipped, or a separate window. Round 06 of phase 8 made the card explain itself and round
03 made it scroll, so a card page is the cheapest place with room; a strip is the most readable and the largest change.

## Rounds

- `01-the-arrangement.md` — **not written yet**, on purpose: it is the round the two questions above shape. It will hold the
  `Arrangement` type, the clock asking it which pattern to play at the bar (through `pattern_swap`), and the `arrangement` field
  with its `SAVE_VERSION` bump.
- A second round for the face, once question 2 is answered.

## Non-goals, whatever the answers

- Migrating an arrangement a newer build wrote: the version rule already refuses a newer document (`phase 7` round 01).
- A second transport, a loop range, or arrangement editing while the tape is rolling beyond what the existing `CLEAR?`-style
  arming gives.
- Stems, a rack-wide transpose, a global transport over several racks — all wishlist, none of them this.

## Gate

Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A task ends with the gates green, its `## Progress` line current, and a commit;
the branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).

## Rulings this phase rests on, and what they cost if wrong

| Ruling | Cost if wrong |
|---|---|
| Nothing is built before the two questions above are answered | A round of work in the wrong shape, thrown away. The alternative — guessing — is what the wishlist's "a face to write and see it, which is the expensive part and the player's to decide" warns against. |
| An arrangement drives patterns **through `pattern_swap`**, not by a second path to the engine | The bar-line rule and the armed-`CLEAR` behaviour get a second implementation that can drift from the first. |
| The arrangement lives in `SavedState`, so it is a `SAVE_VERSION` bump | A version bump for one field; the alternative is a side channel that is not a document, and the wishlist says the bump is the price. |
