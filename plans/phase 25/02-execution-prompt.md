# Phase 25 execution prompt — next session

You are executing **Phase 25 — DX7-style FM machine (phase 1)** in `/home/ian/Projects/takkaacid`.

## Start here

- Branch: `phase-25-fm-machine` (already cut from `main` at `4a7df11`; design doc commits `7e5494c` + `eae3817` are on it).
- Read in this order:
  1. `AGENTS.md`
  2. `docs/superpowers/specs/2026-12-16-dx7-fm-machine-design.md` — the approved design; it is binding where the plan is
     silent (including the builder-check settlements on FM tone/VCA/velocity semantics, pinned reference revision and the
     golden comparison boundary)
  3. `plans/phase 25/00-phase-25.md`
  4. `plans/phase 25/01-dx7-fm-machine.md` — the design summary, tests, 12-task checklist and `## Progress` ledger

Do not re-brainstorm the design or reopen the decisions in the spec's "Builder check" settlements and existing
approaches.

## How to execute

- Use `superpowers:executing-plans` and work **inline / Native** — implement every task in this session yourself; do not
  dispatch an implementer subagent per task. One fresh read-only subagent reviews the whole branch at the end.
- Follow **TDD**: write the failing test named by the task first, run it and see it fail, implement the minimal code, run
  it to see it pass, then run the task's full gates. Keep sampler/poly/acid/drums bit-exact.
- Execute tasks in order. Do not stop between tasks to check in unless a player-owned decision is needed; decide
  engineering questions yourself and record them in `## Progress` as:
  `Ruling: <what you decided> — <why> — <what it costs if wrong>`.
- Before Task 2, fetch the pinned `m-vave/fm1_open` commit `1c93fc6b3cf8a121b0cd1f96c117583972779087` outside the repo,
  generate the golden fixtures with a documented harness, check them in with their README, and keep attribution notices
  (Apache-2.0, Google MSFA, M-VAVE modifications). Never copy GPL `app/*` code or patch data, and never ship FM1/Yamaha/
  Dexed factory data.
- After each task:
  - update that task's checkboxes and `## Progress` line in `plans/phase 25/01-dx7-fm-machine.md` with the work, test or
    proof, any rulings, and cost if wrong;
  - run `cd rust && cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings &&
    cargo fmt --check` (plus `./docs/guide/check.sh` when Task 11 moves the book);
  - commit the task with a clear message (`feat(core): ...`, `feat(app): ...`, `feat(persist): ...`, `docs: ...` as the
    plan says).
- One cargo writer at a time. Wait for any running cargo/build to finish before starting another. After `cargo fmt` or any
  external rewrite, re-read the region for fresh hashline anchors. Believe `cargo` over stale LSP diagnostics.
- Follow the conventions in `AGENTS.md`: no `_` arms or `==`/`!=` on catalogue enums, one catalogue per kind, no
  positional index maps, no dead `pub fn`, no magic catalogue lengths, no locks/allocations on the audio path, no font
  glyphs, stable egui ids, notice over `eprintln!`/silent writes, keep `SavedDevice` fields/order unchanged except the
  append-only `fm` block and version bump, keep the book current, and kill any `takka-acid`/`Xvfb` you launch.
- Do not push or open a PR unless the user asks after execution.

## Finish

1. Run all gates green: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo fmt --check`, `./docs/guide/check.sh`.
2. Dispatch a fresh read-only subagent over the full branch diff against `main` written to a file (not the session's
   reasoning), with the plan's Files/Interfaces blocks, the spec and `AGENTS.md`. Ask it to judge scope, conventions and
   missing tests, reporting severity with file:line.
3. Re-grade findings; fix Critical/Important findings with RED->GREEN tests, ledger deferred minors and any rulings in
   `## Progress`, re-run all gates, and commit. Do not edit writes from the reviewer.
4. Leave the branch ready for PR and report: what landed, review findings and what was done/ruled, deferred minors,
   rulings made with cost if wrong, and final gate results.
