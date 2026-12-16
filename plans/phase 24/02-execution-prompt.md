# Phase 24 execution prompt — next session

You are executing **Phase 24 — MIDI effects** in `/home/ian/Projects/takkaacid`.

## Start here

- Branch: `phase-24-midi-effects` (already cut from `main` at `a7a8047`; design and plan commits are on it).
- Read in this order:
  1. `AGENTS.md`
  2. `docs/superpowers/specs/2026-12-15-midi-effects-design.md` — the approved design; it is binding where the plan is
     silent
  3. `plans/phase 24/00-phase-24.md`
  4. `plans/phase 24/01-midi-effects.md` — the design summary, tests, 10-task checklist and `## Progress` ledger

Do not re-brainstorm the design or reopen the decisions taken in the spec's “Decisions taken in conversation” and
“What is left to the builder” sections.

## How to execute

- Use `superpowers:executing-plans` and work **inline / Native** — implement every task in this session yourself; do not
  dispatch an implementer subagent per task. One fresh read-only subagent reviews the whole branch at the end.
- Follow **TDD**: write the failing test named by the task first, run it and see it fail, implement the minimal code, run
  it to see it pass, then run the task's full gates. Keep the existing no-effect path bit-exact.
- Execute the tasks in order. Do not stop between tasks to check in unless a player-owned decision is needed; decide
  engineering questions yourself and record them in `## Progress` as:
  `Ruling: <what you decided> — <why> — <what it costs if wrong>`.
- After each task:
  - update that task's checkboxes and `## Progress` line in `plans/phase 24/01-midi-effects.md` with the work, test or
    proof, any rulings, and cost if wrong;
  - run `cd rust && cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
    cargo fmt --check` (plus `./docs/guide/check.sh` when Task 9 moves the book);
  - commit the task with a clear message (`feat(core): ...`, `feat(app): ...`, `feat(persist): ...`,
    `docs: ...` as the plan says).
- One cargo writer at a time. Wait for any running cargo/build to finish before starting another. After `cargo fmt` or any
  external rewrite, re-read the region for fresh hashline anchors. Believe `cargo` over stale LSP diagnostics.
- Follow the conventions in `AGENTS.md`: no `_` arms or `==`/`!=` on catalogue enums, one catalogue per kind, no
  positional index maps, no dead `pub fn`, no magic catalogue lengths, no locks/allocations on the audio path, no font
  glyphs, stable egui ids, notice over `eprintln!`/silent writes, keep `SavedSlot` fields/order unchanged except the
  version bump, and update the book before the branch is done.
- Do not push or open a PR unless the user asks after execution.

## Finish

1. Run all gates green: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo fmt --check`, `./docs/guide/check.sh`.
2. Dispatch a fresh read-only subagent over the full branch diff against `main` written to a file (not the session's
   reasoning), with the plan's Files/Interfaces blocks, the spec and `AGENTS.md`. Ask it to judge scope, conventions and
   missing tests, reporting severity with file:line.
3. Re-grade findings; fix Critical/Important findings with RED→GREEN tests, ledger deferred minors and any rulings in
   `## Progress`, re-run all gates, and commit. Do not edit writes from the reviewer.
4. Leave the branch ready for PR and report: what landed, review findings and what was done/ruled, deferred minors,
   rulings made with cost if wrong, and final gate results.
