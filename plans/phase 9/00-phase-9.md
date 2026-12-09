# Phase 9 — the code a human can hold, before the next instrument

Phase 9 was opened as *the arrangement*. The player changed it on 2026-12-08, before any of it was built:

> We are changing phase 9. We are no longer doing the arrangement at this stage. Let's run a pause before the next stage and add
> some quality control here. … I want the code to be easily maintained by a human as well as an AI.

So this phase is **a quality pause**: the refactors that make the next feature cheap, and the standards that keep them cheap.

The complaint that started it, and it is representative rather than isolated:

> In `tips.rs` … `match self { Control::Waveform => TIPS[0], … }` — this type of thing is unmaintainable by a human. We can't have
> integer indexes pointing to arrays with dozens of elements. No human will be able to understand this.

That file keeps one fact in four lists that must agree. The audit found the same family in nine `index()` matches, four `==` kind
checks that a third device kind would slip past, three hand-copied document families, and 21 test files that each re-declare the
harness `tests/common` already provides. None of it is broken today — the lists currently agree — which is exactly why it is worth
stopping for: the bug is latent, and the repo has already paid for this class twice.

Rounds live here as `NN-topic.md`, one per round, in the shape the earlier phases use.

- [`01-the-maintainability-audit`](01-the-maintainability-audit.md) — **the round in flight.** Thirteen steps, mechanically
  sequenced: the nine `index()`s derived, `settings::Action` deleted, a theme row carrying its scheme, one card face and one key
  frame, `tests/common` absorbing the harness — then the file the player named, where a control's help becomes part of its own
  declaration and `TIPS[` stops existing. Pure moves first (the suite is the proof), behaviour changes last (each with its test).

**State: round 01 is done.** All thirteen steps are on `phase-9-maintainability`: 1–6 in PR #24 (`c940684`), 7–9 in PR #25
(`4fcd587`), and 10–12 with the minors both earlier reviews left open in PR #26 (`9346916`). Step 13 — the standard — landed early
with the first branch, in `AGENTS.md`'s *One list per fact*. Every branch was reviewed by a subagent that wrote none of it, and
[`01-the-maintainability-audit`](01-the-maintainability-audit.md)'s `## Progress` records what each review found and what was done
about it. The audit that produced the plan was a subagent's, too, and every finding was checked against the tree before it was
written down. The phase branch's own review against `main` is the last record in that Progress; the branch lands when the player
asks for it.

**What phase 9 does not do:** the arrangement. Its two open questions are recorded below so the round is not re-derived when the
player comes back to it, and nothing about the audio path, the save file's bytes or the guide's pages moves during the refactors.

**Rulings this phase rests on, and what they cost if wrong:**

| Ruling | Cost if wrong |
|---|---|
| The arrangement is deferred, not cancelled, and phase 9 is spent on maintainability | A phase's worth of time without a new feature. The alternative — building the arrangement on top of four parallel lists and a 570-line frame — pays for the same refactor later, at a higher price, with a new feature tangled into it. |
| Every refactor lands as a **pure move** where it can, proved by the existing 85 test targets | A refactor that changes behaviour without a new test is a defect with a green suite. A step that cannot be done purely stops and is re-planned. |
| The tip data becomes **part of the control's declaration**, via one table that emits the enum, `ALL` and the lookup | A 20-line macro a reader must understand once. The alternative keeps four lists and the latent mislabelling the player objected to. |
| The standard is written into `AGENTS.md`, not only into this plan | A plan is read by the session that executes it; `AGENTS.md` is read by every session. The rules have to live where the next agent looks. |

## The arrangement, deferred — what it needs when it comes back

The phase this was going to be, kept because the analysis is real and someone will want it:

An **arrangement** is a sequence of sections over bars, each naming a bank and a pattern, so the rack plays a tune instead of one
pattern repeated. What exists today: `ui::pattern_swap` is the only thing that changes a pattern (`swap_now` decides *when*, `main`
calls it once a frame at ~`main.rs:277`, `adopt` puts it on the panel and the engine); each device's pattern is its own
(`Device::bank`, `SharedState::pattern`, `PatternBank::current`); nothing counts bars (`Clock` has steps, not bars); and
`persist::SavedState` has no arrangement field, so it is a `SAVE_VERSION` bump on top of 14.

Two questions shape it, and both are the player's:

1. **Rack-wide sections, or a lane per device?** The wishlist's "sections of N bars, each a bank and a pattern" reads rack-wide; a
   lane per device is what "a normal DAW" would mean and is a matrix instead of a list.
2. **What writes the list?** A card page has the room (phase 8 rounds 03 and 06 made it browse and explain itself); a strip in place
   of the step row is the most readable and the largest change.

## Gate

Unchanged: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
`./docs/guide/check.sh` whenever the book moves. A step ends with the gates green, its `## Progress` line current, and a commit; the
branch is reviewed at the pull request by a subagent that wrote none of it (`AGENTS.md`).
