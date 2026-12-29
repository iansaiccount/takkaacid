# AGENTS.md — takka-acid

A TB-303-style acid bass synth: a Rust audio engine and an egui/eframe panel. Two crates in one workspace:

- `rust/crates/acid-core` — the engine. Oscillator, filter, VCA, sequencer, pattern and bank types. No UI, no egui.
- `rust/crates/acid-app` — the panel, the seam between the two threads (`state::SharedState`), MIDI in, and persistence.
  Panel behaviour is tested by driving `draw_panel` through real egui frames in `rust/crates/acid-app/tests/*_live.rs`.

`plans/` holds one plan per round of work, numbered, and one directory per phase: `phase 1/` is the finished rounds,
`phase 9/` is the round in flight, `future/wishlist.md` is where an idea goes before it earns a round. Each phase directory
opens with a `00-` overview that says what the phase is and which plan to take next. `EAR_TESTING.md` is how to judge the
sound by ear.

## Agent extensions
Always use graphify query for questions about the codebase where possible. Update the graph after.

We should be automatically using the git hook to update the graph.! 

### Web search

`web_search` must call the local SearXNG server only: pass `provider: "searxng"` on every call and never use DeepSeek or any other remote search provider. SearXNG runs at `http://localhost:8080` (configured in `~/.config/pi/web-search.json`). If it is not running, stop and ask the player to start the search server before doing any web research; do not fall back to a remote provider.

### Two traps that have already cost a session

**A language-server finding goes stale, and `cargo` is the authority.** When a diagnostic names a file this round has already
changed, it can outlive the fix by half an hour: the server's cache entry is checked and never retired, so it reports an error
that a green build has already answered. Re-run `cargo check -p acid-app --all-targets` and believe that; do not re-read the file
to look for what the server claims, and do not change code to satisfy it. A finding on a file this round has *not* touched is a
real finding and is treated as one.

**Line anchors do not survive a rewrite of the file.** An edit tool that addresses a line by the anchor it carried when it was
last read — `read`/`replace`/`replace_match`/`insert`/`copy`/`move` in pi — refuses the edit the moment anything rewrites the file
underneath it, and `cargo fmt` does exactly that, as does another session's write. After a `cargo fmt`, a formatter, or any write
from outside, re-read the region and take the fresh anchors instead of retrying the old ones. Two consequences worth knowing: a
range of whole lines is replaced with `replace` and its `remove_from`/`remove_to`/`text`, while `replace_match` is for a fragment
inside one line; and a same-message batch replies only with its combined diff, so anchors for the edit *after* the batch are read
from that diff, not reused from before it.

## Gates

Every change that touches code or the guide ends here, all three green, and the book's own check with them when the change touches it. A documentation-only change (for example editing `AGENTS.md`) does not need the cargo gates; run `./docs/guide/check.sh` only when the guide moved.

```bash
cd rust
cargo nextest run --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check

./docs/guide/check.sh   # from the repo root, when the guide moved
```

The test step is `cargo nextest run --workspace` (nextest 0.9.154; install with
`cargo install cargo-nextest --locked`, or `curl -LsSf https://get.nexte.st/latest/linux | tar zxf
- -C ~/.cargo/bin`).

Run it with `cargo run -p acid-app --bin takka-acid`, and `--midi-map` to print what the app makes of every note
number without opening an audio device or a window.

### Kill the app when you are done

A `takka-acid` left running keeps the audio callback and its GUI event loop alive and can pin a core long after the task that
started it finished. The same goes for an `Xvfb` server opened for screenshots. Anything that launches the app — `cargo run`,
the built binary, or the screenshot recipe below — ends with that process dead:

```bash
pkill -x takka-acid 2>/dev/null || true   # exact name; `pkill -f takka-acid` also matches the shell line running it
pgrep -x takka-acid || true               # must print nothing before you report the task complete
```

Kill the exact `Xvfb` PID (or display) you started and never the machine's pre-existing servers on 1280 × 800; `pgrep -a Xvfb`
should list no server you opened. Check this at the end of every task, not only before a push.

### What the gates cost, and why they were slow

Measured on 2026-12-26, 24 cores, `btrfs` over `dm-crypt`, warm tree (suite grown to 155
test binaries: 92 `acid-app` integration tests + 63 `acid-core` ones):

| step | cost |
| --- | --- |
| `cargo nextest run --workspace` (2588 tests, pruned tree) | **~3 s** locally with `[profile.test] opt-level = 1` (~18 s at opt 0); ~4x that on CI's 4-vCPU runner |
| cold `cargo test --workspace --no-run` (empty target, `opt-level = 1`) | ~95 s locally (was ~40 s at opt 0) |
| `cargo test --workspace --no-run` after touching `acid-app`'s lib (96 test binaries relinked, pruned tree) | 12 s |
| the same relink with an unpruned `deps/` (2.9 M entries) | **55 s** |
| `cargo clippy --workspace --all-targets` / `cargo fmt --check` | 0.1 s / 0.4 s |
| `target/` after a prune / unpruned | ~20 GB / 54 GB |

The gates are not slow to *compile*; they are slow to *link* and slow to *run*. Every `tests/*.rs` in
`crates/acid-app` is its own crate that statically links egui, eframe and std, so `--all-targets` links
~155 separate executables, and one edit under `src/` relinks all 96 `acid-app` ones.

Two things used to make that catastrophic, and both are now fixed; do not undo them without measuring:

1. **`rust/Cargo.toml` keeps `debug = 1` (line tables) and `split-debuginfo = "unpacked"`.** With rustc's
   default `debug = 2` each test binary was **240-350 MB** of DWARF, `target/` reached **100-112 GB**, and the
   same relink-after-an-edit took **509 s**. Line tables keep `backtrace` and breakpoints working. If a full
   `debug = 2` is ever needed, set it in a temporary env var (`CARGO_PROFILE_DEV_DEBUG=2`) for that one
   command, never in the manifest.
2. **`target/debug/deps` collects orphaned build clutter and it is never garbage-collected.** Every test-crate
   compile with `split-debuginfo = "unpacked"` drops per-CGU `.dwo` sidecars into `deps/` (~6 k new names per
   relink, hard-linked to the incremental copy); killed rustc runs leave `.rcgu.o` objects; crate-hash changes
   leave old `-<hash>` binaries (586 executables, 31.6 GB in all, up to five generations of each
   `acid-app` test binary at ~136 MB apiece). By 2026-12-26 `deps/` held **2.89 M
   entries** (2.75 M unreferenced `.dwo`, 87 k `.rcgu.o`) and `rustc` walks `deps/` with `getdents64` while
   linking, so 24 parallel links serialized on the btrfs directory inode lock: 55 s instead of 18 s. Run the
   `prune-cargo-target` skill (`.agents/skills/prune-cargo-target/`) whenever `ls -U rust/target/debug/deps |
   `wc -l` is over ~100 k or a warm relink exceeds ~20 s; it keeps Cargo's live test and dev-build artifacts,
   every `.dwo` on disk they reference and the `.d` files, prunes old incremental dirs, and never delete
   anything else inside `deps` by hand.

Two more, when the gates still feel slow:

- **Finish the whole cycle with one writer.** Two `cargo` invocations in this workspace at once - an agent's
  `clippy` beside a human's `test` - serialize on the target directory and each appears to hang.
- **The run phase is ~3 s locally with `[profile.test] opt-level = 1`.** `cargo nextest run --workspace`
  runs 2588 tests in ~3 s (46 s of CPU over 24 cores); CI's 4-vCPU `ubuntu-latest` runner is ~4x that
  (~12 s). The opt-level was added after the suite was trimmed: `no_alloc` renders 25-block windows split
  into parallel tests (1 000 -> 100 -> 25 blocks); `demo_levels` renders takes in parallel per demo in one
  merged take test (level assertion folded in) and renders `the_drum_take_reads_the_slot_it_plays`'s two
  takes on two threads; the two pitch tests are one parallel pass over the 29 recordings. The cost is the
  cold test build: ~95 s from an empty target instead of ~40 s, because `[profile.test]` rebuilds every
  dependency at opt 1 (a CI cache miss after a profile change is ~7 min on 4 vCPUs, one time); a warm
  CI's `rust-cache` key in `.github/workflows/ci.yml` is `test-opt-level-1` for this profile:
  bump it whenever `[profile.test]`'s opt-level changes, because rust-cache does not key on
  `[profile.*]` (the old key keeps restoring the previous profile's artifacts and cargo then
  rebuilds every test-profile dependency on every run).
  relink after touching `acid-app`'s lib is ~12 s and `cargo build`/`clippy` stay on the `dev` profile
  (opt 0). If CI overall gets slower, delete the `opt-level = 1` line from `[profile.test]` and prune
  `target/`; `mold` (or `lld`) as the linker is the next one for the link step (neither is installed
  here).

## Documentation

The book is `docs/guide`: an mdBook whose pages are `src/NN-topic.md`, numbered in reading order, with the table of contents in
`src/SUMMARY.md` and the screenshots in `src/img/`. It is the only documentation — the README summarises, the plans record
decisions, and neither is a substitute for the page a player reads.

**Functionality is documented before it is pushed.** No push leaves the book describing behaviour the app no longer has. A
change is finished when the page that describes it says what it now does — in the change's own commit where the change is a
feature, and in any case in the same push, never in a follow-up branch nobody pairs with the work. A guide that contradicts
the panel is a bug, and a stale screenshot is a contradiction the eye believes. If a change is invisible to the guide, say why
in the plan's `## Progress` — a new internal invariant, a refactor with no behaviour, a fix to something the book never
claimed.

Editing the book:

- **A new page** is `src/NN-topic.md` with the next number, a line in `src/SUMMARY.md` under the part it belongs to, and a
  cross-reference from the page a reader would arrive from — for example `` [`19-a-devices-card`](19-a-devices-card.md) ``.
- **Changed behaviour** edits the page in place. Prose names controls as the face spells them, in backticks: `COLOUR`,
  `MUTE OFF`, `CHANNEL`. A claim worth pinning is added to the fact list in `docs/guide/check.sh`, which fails when the guide
  stops saying it — that list is why a removed feature cannot leave a sentence behind.
- **A screenshot** goes through `docs/guide/src/img/README.md`, which records per image the state and the command that took
  it. A new picture gets a row there; a retaken one gets its row updated. Both files travel with the code that changed them.

Taking screenshots — no display, real app, the design size at 2×:

```bash
cd rust && cargo build -p acid-app --bin takka-acid
Xvfb :86 -screen 0 2000x1400x24 & XVFB_PID=$!
DISPLAY=:86 WINIT_X11_SCALE_FACTOR=2 LIBGL_ALWAYS_SOFTWARE=1 WAYLAND_DISPLAY= \
  TAKKA_ACID_DATA_DIR=/tmp/takka-guide ./target/debug/takka-acid & APP_PID=$!
# when the grabs are done: kill "$APP_PID" "$XVFB_PID"
```

`TAKKA_ACID_DATA_DIR` must be a fresh directory so the picture shows a first run and nothing of the photographer's own.
The window is 1960 × 1340 (980 × 670 logical, doubled): `xdotool search --name takka` finds it, `xdotool mousemove X Y` and
`xdotool click 1` drive it with X and Y **doubled** from logical coordinates, and `import -window <id> NAME.png` grabs it.

A picture of the mixer screen (`mixer.png` or any picture showing the mixer strips) or of the Song face (`song.png` or any
picture showing the song timeline) is taken with the rack populated: at least six different devices and a few different
themes, so the strips/lanes and their theme colours are in the grab; a first-run single-device console does not show the
strips, the lanes or any theme colour.

**Check the display before you trust a grab.** On this machine something pre-starts `Xvfb` on display numbers at **1280 × 800**,
and a request for a bigger screen on a taken display fails quietly ("Server is already active") while the app and the grab both
use the small one — a whole round's screenshots were 1280 × 800 for that reason. So: pick a display, run
`DISPLAY=:N xdotool getdisplaygeometry`, and only launch the app if it says `2000 1400` or more; `xdotool search --name takka`
followed by `xdotool getwindowgeometry` must then say `1960x1340`. If it does not, the picture is the wrong size and no amount
of cropping will fix it.
A crop is a second grab with `-crop`, never a cut-out of a finished image. Rect coordinates come from the layout
(`ui/layout.rs`, `ui/strip.rs`, `ui/device_card.rs`), not from reading a screenshot; and park the pointer away from the panel
before a grab, or a hover tooltip lands in the book.

Then `./docs/guide/check.sh`, which proves every page and every image a page names exists and every pinned fact is still said.



## Review at the pull request

**Every change reaches `main` through a pull request — never a direct push.** The ruleset's bypass list lets the owner push
straight to `main`; that is a trap, not a licence. If a push would be rejected, the branch is on the wrong path; open a PR and let
the review flow do its work.

**The branch is reviewed, not every commit.** A task's last step is: run the gates, keep the task's `## Progress` line current,
and commit. The review happens once, on the branch, when it is ready for a pull request — a subagent reads the whole diff against
the plans that produced it, and what it finds is fixed on the branch before the PR merges. A change the player asks to have
reviewed is reviewed when they ask, wherever it sits.

**The reviewer is a subagent.** Dispatch one as a separate agent that did not write the code and has not seen the session that
did. The executor reviewing its own branch is not a review: it reads what it meant to write, and the questions below are exactly
the ones an author cannot answer about their own work. There is no fallback to self-review — if the harness offers no subagent
tool, say so and stop before opening the PR rather than pretend the branch was gated: record the blocked review in the plan's
`## Progress` and take it to the human partner, because an unreachable reviewer is a blocked round, not a licence to review your
own work.

Give it the plans' **Files** and **Interfaces** blocks and the branch's diff against the base, not the session's reasoning, so it
judges the change against what was claimed. It reports; it does not edit — a round has one writer, and the executor applies what
the review found, so that what merges is what was read. It answers:

- **Does the branch do what the plans said, and only that?** Extra work smuggled into a branch is a finding.
- **Does it break a convention in this file?** A second hand-kept list, a `_` arm on a catalogue enum, a font glyph, a lock or an
  allocation on the audio path, a change to the save file, an `egui::Id` renamed.
- **What does it leave untested, and is that deliberate?** A missing test is a finding; a deferred one must be in the plan's
  Progress with the reason.

**Act on the findings yourself, then carry on.** A review is not a question for the player: the executor fixes what it found,
records it, and merges once the gates are green again. Stop and ask only when a finding needs a decision that is the player's and
not the code's: a face they will see, a word they will read, a feature that is not this round's, or a finding whose two fixes
cost materially different things. Everything else — a duplicated mapping, a missing test, a doc that lies, a `_` arm, a gap in a
catalogue — is the executor's to settle. A subagent that could not be reached, timed out, or answered about the wrong diff is a
review that did not happen: re-dispatch it, and do not open the PR on the strength of the gates alone.

A review nobody acted on is worse than no review, because it looks like one: the plans' `## Progress` records what the branch
review found and what was done about it, including a finding the executor disagrees with, which is written down with the reason
it stood rather than dropped.

## Planning

Write the plan into `plans/<the phase in flight>/NN-topic.md` before touching code, in the shape plan 30 and plan 31 use: what
is wrong today, the design, the tests that make it safe, a numbered task list, and non-goals. Progress one task at a time and
keep a `## Progress` section at the end of the plan current — a task, the test or mutation check that proves it, what the review found,
and any ruling
you made with what it costs if wrong. A later session resumes from that section and `git log`, not from memory.

`.superpowers/` is git-ignored scratch for review ledgers; nothing in it is part of the project.

## Executing a plan task in a subagent

Run each plan task in a fresh subagent, one at a time, and wait for its result before launching the next. The parent is the
orchestrator: its context holds the plan location, rulings and progress, not the code, logs and screenshots of every task. A
single session that carries the whole round in one context costs several times what a cold child per task does, and the plan's
`## Progress` section already holds the memory a cold child needs.

- **One task per child.** The child starts cold: give it the repo path and working directory, the plan path and task number, any ruling that is not
  written in the plan, the gates to run, and when to stop. Do not paste session history into the brief.
- **Do not fork the parent's context.** Fresh context is the point; a forked child inherits the whole accumulated window.
- **Sequential, one writer.** Wait for the child to finish before the next starts. Parallel workers share `rust/target` and the
  working tree, so they serialise or corrupt the build; read-only reviews may run in parallel when needed.
- **The child owns the task end to end.** It edits, runs the gates, updates the plan's `## Progress`, and commits. Its report back
  is short: files changed, gates and result, commit, blockers. Write long output to a file and return the path; never dump diffs,
  logs or images into the parent's context.
- **Do not delegate a one-line change** unless the parent would otherwise read or paste large files or run the gates; the cold
  system prompt is a fixed cost every child pays.
- **Screenshots, large docs and plans belong in the child.** A guide PNG read is a few hundred KB of session file and stays in
  that child's context for the rest of its run; the parent should only receive the path or the verdict.
- **A plan's review task is the read-only reviewer of `## Review at the pull request`, not one of these children.**
- **Route the model by role, and read the cost back.** Implementation workers run on the fast cheap tier (`model: "deepseek/deepseek-flash:low"`); the plan already carries the design, so `:high` reasoning is wasted output tokens. The read-only PR reviewer is the one child on the strong tier (`model: "deepseek/deepseek-flash:high"`). Each child's `*_meta.json` records `cost`, `turns`, and `input`/`output`/`cacheRead`, so a round's spend is measurable per task — read it rather than guessing which child was dear.
- **A child that thrashes is the expensive one, not the model.** Measured 2026-12-21: phase 41's Task 3 — the six-knob widening, slot + save + automation + face in one child — ran 202 turns over 30 minutes, pulled 35.2M cache-read tokens, and cost $2.21, half the round's $4.51, while the other six children were $0.21–$0.50 apiece. Split a task at a natural seam (a catalogue or crate boundary) before it touches that many files; a child re-reading the same files over and over is stuck, not progressing — kill it, split the task, and re-dispatch.

## Code conventions

**One catalogue per kind of control.** A control's identity — its slot, caption, learn target and the atomic it
drives — lives in one module: `crate::knobs::Knob` for the seven tone knobs, `ui::scale::Scale`, `ui::switches::Switch`,
`ui::tips::Control`, `midi::cc::CcTarget` for what a controller can drive, and `device::DeviceKind` for the kinds the
picker offers and the strip's `+` greys at. The one mapping that crosses two of them, a knob's hover help, is
`ui::tips::Control::for_knob`, kept with the tip table so the catalogue names no view type. Derive orders and lengths
from those catalogues (`Knob::ALL.len()`, `LEARNABLE` built from `Knob::ALL`) instead of writing a second positional
list; the two bugs this repo has already paid for were both a hand-kept second list.

**No `_` arm on a catalogue enum.** A `match` over one of those enums is written out in full, so adding a variant fails to
compile where a decision is needed. `_` is for genuinely open input (a `u8` controller number), never for a catalogue.

**One mapping per question.** If two functions answer "which atomic does this knob drive" or "which slot does this control
teach", one of them is a bug waiting for a reorder. Put the mapping in the module that owns the type it produces.

**A new face control is a question for the player before it is code.** When a change adds a control to the face, ask the
player whether it should also be learnable through MIDI `LEARN` and added to the shipped mapping templates where
applicable — do not assume either way, and do not add a control that silently skips both.


### One list per fact — the maintainability rules

The rules above are the ones this repo already paid for. These are the ones the phase 9 audit found, and they exist because the code
must be editable by a human and by an agent who has never seen it: an invariant the reader has to *remember* is an invariant an
agent will break, silently, with a green suite. The audit and the steps that pay them down are
[`plans/phase 9/01-the-maintainability-audit.md`](plans/phase%209/01-the-maintainability-audit.md).

1. **No positional index maps.** A catalogue variant's position is `ALL.iter().position(..)`, never a `match` returning literals.
   `Scheme::index` is the shape; the nine `match`es beside a `ALL` that restate its order are the bug.
2. **If two lists must agree, one emits the other.** A `(variant, data…)` table emits the enum, `ALL` and the lookup together, or
   the data is attached to the variant and `ALL` is derived. A `const` array paired to `ALL` by position and guarded by a comment is
   not a table.
3. **No `==` on a catalogue enum.** Comparing variants is a `match`, written out, so a new variant fails to compile where a decision
   is owed. `if kind == DeviceKind::Acid` is the no-`_`-arm rule with the compile error removed.
4. **"Appended, so no position moves" is a bug report, not a design note.** It says a position is load-bearing. Derive the position,
   or pin the contract in bytes with a test — `Drum`'s bit layout is a save-file fact and is pinned as one.
5. **A test may not pin a position.** `assert_eq!(Control::ALL[15], Control::Tooltips)` tests the duplication, not the behaviour.
   Assert the relation (`for_knob(Knob::Waveform) == Control::Waveform`) or the content (titles distinct, ASCII, three words).
6. **One enum per axis.** Two enums over the same variants — `Request`/`Action`, `Kind`/`Door`, `Shortcut`/`TapeKey` — is a hand-kept
   second list with a renaming `match` between them. One of them becomes an accessor on the other.
7. **Append-only is not a design.** See rule 4. A comment that explains why an entry must go last is a refactor waiting; if the order
   is a format contract, a test says so in values.
8. **A failure the player can cause is a `notice`.** `eprintln!` is for the developer and a GUI player never sees it; a silent
   `let _ =` on a write is a save that can be lost. `PanelState::notice` is the one channel to the player.
9. **A `pub fn` has a caller.** Dead `pub` is a second answer waiting to drift: `cc::mapping_lines` was written to generate the help
   card, the card hard-coded instead, and the copy can now disagree with the map.
10. **A magic number beside a catalogue is that catalogue's length.** `("knob", 7)`, `[0.5; 7]`, `&ALL[40..49]` — write
    `Knob::ALL.len()` or a name, and an `egui::Id` that a drag is routed by counts as behaviour.
11. **One test harness.** `rust/crates/acid-app/tests/common/mod.rs` owns `screen`, `click`, `run_on`, `painted_text` and the card
    helpers; a test file that declares its own `fn screen()` is a second geometry, and eight copies of the `Shape::Text` walker are
    eight chances for a test to read a different panel from the one the player sees.
12. **A frame function reads as an outline.** `main`'s `logic` is a few hundred lines of unrelated drains today; a reader has to
    hold the frame order in their head. Extract the drains into named methods and leave the order visible in one screen.

When you touch a file that breaks one of these, fix the instance you touched or record in the plan's `## Progress` why it stands.
A new catalogue, a new `index()`, a new `pub fn` with no caller and a new test harness copy are all findings a reviewer will raise.

**Test behaviour through the panel.** A panel feature gets a test in `rust/crates/acid-app/tests/*_live.rs` that pushes
egui `RawInput` frames through `draw_panel` and asserts on the `SharedState` or the `PanelState` — not on a private helper.
A widget's `egui::Id` is part of its behaviour: a drag in progress is routed by id, so renaming one silently breaks it.

**The save file is a contract.** `persist::SavedState` field names and order are what older builds read; a change to them
is a `SAVE_VERSION` bump, and `tests/persist.rs` pins the bytes. Panel state that `main` owns travels through
`SavedState`, not through a side channel.

**Dialogs live in `main`; paths live in `persist`.** A file dialog is `rfd` and belongs in the `main` binary, where it is
allowed to block; the work it leads to is a plain path function in `persist` (`export_song`, `import_song`, `save_song`),
so it can be tested without a display. `import_song` never overwrites: it lands beside a taken name. `save_target` is the
only place that decides whether a save writes in place or makes a new file, so the rule cannot drift between the button and
the handler.

**A message is a notice, not a dialog.** `PanelState::notice` says something on the status line for a few seconds and
clears itself; nothing the panel says should ever need dismissing, and nothing it says should die with the card that
caused it.

**Three threads, two rules.** The panel — and the MIDI handlers, on midir's thread — write atomics on `SharedState`; the
audio callback reads them and allocates nothing. Never hold a lock across the audio path, and never read the engine's
pattern from the UI thread without going through the `ArcSwap`. `device::BusState` is the one thing both readers share:
`Rack::publish` writes it, the mixer loads it once per block and each port's `Router` loads it once per message, and
neither may lock or allocate around it.

**No font glyphs.** Everything on the face is an egui shape or ASCII text from the bundled font. A symbol drawn with a
character from a system font renders as a box on some machines.

One exception, and one only: `…` (U+2026) marks a line or a device name that was cut, because `...` costs three characters
of a label that has none to spare. It comes from the bundled font, and `ui::text::fit` plus `settings::shorten` are its only
users.
