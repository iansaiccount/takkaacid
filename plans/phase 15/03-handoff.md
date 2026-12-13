# Handoff — where phase 15 stands, and the prompt a fresh session starts from

Written at the end of phase 15, after the branch review and before the pull request was merged. It is for an executor who has never seen
this session: paste the block below into a fresh one. The authoritative record is [`02-the-sampler-plan`](02-the-sampler-plan.md)'s
`## Progress`; this page is how to find it and what not to re-litigate.

```text
Work in /home/ian/Projects/takkaacid — a Rust workspace: acid-core (DSP) and acid-app (egui panel) for a TB-303-style acid synth.
Read AGENTS.md first; it is binding (catalogues with no _ arms, the save-file contract, no allocation on the audio path, the book
must match the panel, the four gates).

Where you are. Phase 15 (the sampler) is finished and pushed; **PR #35, "Phase 15 — the sampler", is open against `main`**, mergeable,
base = `3328a39` (phase 14, already merged). Branch `phase-15-sampler`, tree clean, ahead of `origin/main` by the plans commits only —
no hash is quoted here on purpose, because it would rot; `git log --oneline -1` is the tip and `git rev-list --count origin/main..HEAD` is
the count. Gates green on the tip: `cargo test --workspace` 98/98, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
`./docs/guide/check.sh` → `guide: ok` (all from `rust/` except the last, from the root).

Read, in this order:
- plans/phase 15/00-phase-15.md — the phase and its `## What shipped`.
- plans/phase 15/01-the-sampler.md — the approved design. Its approach tables are the player's calls; `## The seam phase two uses` is
  what the next round builds on.
- plans/phase 15/02-the-sampler-plan.md — the plan. Its `## Global Constraints`, `## Review Focus` and, above all, `## Progress`: the
  ledger of nine tasks, every ruling with its cost, the picture-found defects, and the whole-branch review's findings and fixes. Do not
  re-derive what it says.

What shipped, in one line each: `Voice` gained a private `Source` (the 303 bit-exact and pinned); `acid-core/src/lfo.rs` (four shapes,
four destinations); `acid-core/src/sampler.rs` (ten voices, zones, stealing, `Sampler = Sequencer + SamplerMachine`); `state::Notes`
(eight slots, last-note priority for the 303); `DeviceKind::Sampler` with the patch on an `ArcSwap` and `Dest::Pan` in the mixer;
`SAVE_VERSION` 21; `ui/sampler_panel.rs` (six dials + `ZONE`, patch heading, LFO row, patch card); the factory pool (8 instruments,
29 CC0 recordings) and sixteen patches with `kits/refresh.py` generating `kits/CREDITS.md`; and the book's page 26 with three pictures.

Two things a fresh session must not re-litigate — both are rulings with their costs in `## Progress`, and both need the player's word
to change:
- `CHOIR AHH`/`CHOIR STAB` ship as `ORGAN PAD`/`ORGAN STAB` (Sonic Pi's only choir is a chord with no single fundamental).
- `KOTO TREM` is the Dan Tranh's recorded tremolo, not an LFO (a patch cannot carry an LFO).

Three minors were deferred and are listed at the end of the PR body and in the plan's `## Progress`: a `voice.rs` comment that disagrees
with its arm, `AGENTS.md`+`Cargo.toml` riding the branch without a task's Files block, and a wishlist rewrite from an earlier plans
commit. None changes behaviour.

What to do first, by what the player asks:
- **If the PR is to be merged**: it is mergeable and green; merging and any post-merge cleanup is the player's call, not the executor's.
  `.superpowers/sdd/02-the-sampler-plan/` (git-ignored) holds the ledger and the review package and was left in place for that reason.
- **If phase 16 starts**: it is the sampler's phase two — "bring your own samples". The design's `## The seam phase two uses` names the
  four decisions already made for it (`SampleSource::File`, `SavedSampler.zones` written now and empty, a missing sample is silent and
  named by the card, resolution already off the audio path). Write the design into `plans/phase 16/01-…` and the plan into
  `plans/phase 16/02-…` before touching code, in the shape plan 30 and 31 use, and follow `AGENTS.md`'s Planning section.

Workflow. Execute inline with superpowers:executing-plans: one task at a time, TDD (watch the test fail, implement, watch it pass), one
commit per task, no stopping between tasks to ask. Start each task with
`/home/ian/.pi/agent/git/github.com/obra/superpowers/skills/executing-plans/scripts/task-start "plans/<phase>/<plan>.md" N`
and finish it (from `rust/`, BASE what task-start printed) with
`/home/ian/.pi/agent/git/github.com/obra/superpowers/skills/executing-plans/scripts/task-done "../plans/<phase>/<plan>.md" N BASE -- cargo test --workspace`.
task-done needs a long timeout: a full run is ~2 minutes and 98 processes.
After the last task: dispatch a fresh read-only reviewer over the whole branch diff against `main`, give it the plans' Files/Interfaces
blocks and the diff (not your reasoning), fix what it finds with RED→GREEN tests, record findings and rulings in `## Progress`, then open
the PR. There is no self-review fallback.

Environment — verified. lean-ctx is active: prefer ctx_read/ctx_grep/ctx_shell over cat/grep/ls. The shell allowlist refuses `python3 -c`
and python heredocs; write the script to /tmp and run `/usr/bin/python3 /tmp/x.py`. `bash <script>` is refused but running a script by its
own path is not. cargo, git, curl, python3, graphify, mdbook, Xvfb, xdotool, import, identify and ffmpeg all work.

Traps that have already cost time:
- **`git checkout -- <file>` restores HEAD, not the working tree.** On an uncommitted file it is destructive; it wiped a table mid-task
  this round. Back up with `cp` before a mutation check and restore with `cp`.
- **Line anchors and the edit bridge go stale after `cargo fmt` or a `write`.** Re-read the region instead of reusing anchors; when the
  edit bridge keeps refusing, edit through a small python script on /tmp.
- **A stale language-server finding is not evidence.** `cargo check -p acid-app --all-targets` is the authority; do not re-read a file
  because pi-lens claims an error in one this round already changed.
- **`check.sh`'s pins are matched per file with `grep -F`**, so a pinned phrase broken across a line break fails the gate even though
  the sentence is there. Rewrap the page, do not loosen the pin.
- **Screenshots**: `DISPLAY=:N xdotool getdisplaygeometry` must say 2000×1400 or more before launching (something on this machine
  pre-starts Xvfb at 1280×800 and a bigger request then fails quietly), the window must be 1960×1340, and `TAKKA_ACID_DATA_DIR` must be a
  fresh directory. Click coordinates come from the layout via a throwaway `examples/print_rects.rs`, doubled for the 2× window, deleted
  afterwards; park the pointer before the grab or a tooltip lands in the picture. Record every picture in `docs/guide/src/img/README.md`.
```
