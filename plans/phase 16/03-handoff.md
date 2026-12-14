# Handoff — where phase 16 stands, and the prompt a fresh session starts from

Written at the end of the design session, before any code. It is for an executor who has never seen that session: paste
the block below into a fresh one. The authoritative record is
[`02-bring-your-own-samples-plan`](02-bring-your-own-samples-plan.md)'s `## Progress`; this page is how to find it and
what not to re-litigate.

```text
Work in /home/ian/Projects/takkaacid — a Rust workspace: acid-core (DSP) and acid-app (egui panel) for a TB-303-style acid
synth. Read AGENTS.md first; it is binding (catalogues with no _ arms, the save-file contract, no allocation on the audio
path, the book must match the panel, the four gates).

Where you are. Phase 15 (the sampler) shipped as PR #35 and `main` is at 34f6e00, green at 98 suites. Phase 16 — the
sampler's phase two, "bring your own samples" — is DESIGNED AND PLANNED AND NOT BUILT. There is no branch yet. Your first
act is to cut one from `main`:

    git switch -c phase-16-bring-your-own-samples

Read, in this order:
- plans/phase 16/00-phase-16.md — the phase, and what it is not.
- plans/phase 16/01-bring-your-own-samples.md — the approved design. Its `## The player's calls` and its approach tables
  (A–F) are the player's decisions, already made; `## The how` is what to build; `## Constraints` is binding.
- plans/phase 16/02-bring-your-own-samples-plan.md — the plan: nine tasks, each test-first, with Global Constraints and a
  Review Focus list naming the failure mode each test owns. Its `## Progress` is empty; you fill it.
- plans/phase 15/02-the-sampler-plan.md — its `## Progress` is the ledger of the round this one builds on. Read the last
  third of it for how a ruling is written down here (what it was, why, and what it costs if wrong).

The design in one paragraph. A user patch is a library entry at `<data>/patches/<NAME>/` — a `patch.json` holding zones,
the WAVs beside it — and a session stores the name only, the way a drum device stores a kit name. Importing a WAV copies
it in, measures its fundamental (that measured frequency is the zone's root), decides from its tail whether to cut a loop,
shapes it, and appends the zone. The key ranges are never stored and never set by hand: they are derived from the roots,
so the no-gap rule holds by construction. A missing folder keeps its name, plays silence and says so — the book's rule for
a kit, not a substitute sound. `SAVE_VERSION` 22; `SavedSampler.zones` and `SavedZone` leave the save file.

Five things a fresh session must NOT re-litigate — each is a ruling in the design, with its cost:
- The patch is a name into a library, not audio in the song and not zones on the device.
- The root is measured, not declared; a file with no hearable pitch lands at C3 and says so.
- The card has TWO import rows, `NEW PATCH FROM A WAV` and a conditional `ADD A ZONE`, not one contextual row.
- Delete, no rename.
- A missing patch is silence plus a notice plus the name kept — never `SAMPLER INIT` as a stand-in. A first draft of the
  design said otherwise and the builder check caught it: `docs/guide/src/18-a-rack-of-devices.md` says "the machine keeps
  the silence rather than a substitute", and `main::load_kit_now` matches.

Two things the builder check found that will bite you if you undo them:
- `persist::sanitize` must never touch the disk. It runs on every save through `rack_to_saved` and takes no directory; a
  filesystem check there makes the suite read the developer's own ~/.local/share and drops a name while a disk is
  unmounted. A user patch name resolves in `main`, which owns the directory.
- A silent patch must CARRY THE NAME IT STANDS FOR. `fill_if_silent` compares the published patch's name against the
  wanted name once a frame; a silent patch with an empty name never matches, so it republishes an allocation every frame.
  Task 5's `a_missing_patch_settles_instead_of_republishing` is the test that fails if you lose it.

Workflow. Execute inline with superpowers:executing-plans: one task at a time, TDD (watch the test fail, implement, watch
it pass), one commit per task, no stopping between tasks to ask. Start each task with
`/home/ian/.pi/agent/git/github.com/obra/superpowers/skills/executing-plans/scripts/task-start "plans/phase 16/02-bring-your-own-samples-plan.md" N`
and finish it (from `rust/`, BASE what task-start printed) with
`/home/ian/.pi/agent/git/github.com/obra/superpowers/skills/executing-plans/scripts/task-done "../plans/phase 16/02-bring-your-own-samples-plan.md" N BASE -- cargo test --workspace`.
task-done needs a long timeout: a full run is around two minutes and 98 processes.

After the last task: dispatch a fresh read-only reviewer over the whole branch diff against `main`, give it the plan's
Files/Interfaces blocks, its Review Focus list and the diff (not your reasoning), fix what it finds with RED→GREEN tests,
record findings and rulings in `## Progress`, then open the PR. There is no self-review fallback.

The book is not optional before the PR: Task 7 makes the feature visible, and Task 8 is the page, the pins, the picture
and EAR_TESTING.md. A guide that contradicts the panel is a bug.

Environment — verified. lean-ctx is active: prefer ctx_read/ctx_grep/ctx_shell over cat/grep/ls. The shell allowlist
refuses `python3 -c` and python heredocs; write the script to /tmp and run `/usr/bin/python3 /tmp/x.py`. `bash <script>` is
refused but running a script by its own path is not. cargo, git, curl, python3, graphify, mdbook, Xvfb, xdotool, import,
identify and ffmpeg all work.

Traps that have already cost time:
- `git checkout -- <file>` restores HEAD, not the working tree. On an uncommitted file it is destructive. Back up with
  `cp` before a mutation check and restore with `cp`.
- Line anchors and the edit bridge go stale after `cargo fmt` or a `write`. Re-read the region instead of reusing anchors.
- A stale language-server finding is not evidence. `cargo check -p acid-app --all-targets` is the authority; do not
  re-read a file because pi-lens claims an error in one this round already changed.
- `check.sh`'s pins are matched per file with `grep -F`, so a pinned phrase broken across a line break fails the gate even
  though the sentence is there. Rewrap the page, do not loosen the pin.
- Screenshots: `DISPLAY=:N xdotool getdisplaygeometry` must say 2000×1400 or more before launching (something on this
  machine pre-starts Xvfb at 1280×800 and a bigger request then fails quietly), the window must be 1960×1340,
  `TAKKA_ACID_DATA_DIR` must be a fresh directory, click coordinates come from the layout via a throwaway
  `examples/print_rects.rs` doubled for the 2× window and deleted afterwards, `xdotool windowfocus --sync` before any
  `key`, and the pointer parked before the grab or a tooltip lands in the picture. Record every picture in
  `docs/guide/src/img/README.md`.
- This round's own trap: the pool's 29 roots are real measurements, but the check built on them cannot settle an octave.
  Do not "fix" a detector test by demanding exact notes on real recordings; the plan's two-half test is deliberate.
```
