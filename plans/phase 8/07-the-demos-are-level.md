# Plan 07 — the demos are level

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:executing-plans`, one commit per task, and a subagent review of
> the branch at the pull request (`AGENTS.md`).

**Goal:** every demo renders at the same loudness, and a test says so. The ear check's 11.7 dB outlier is closed by a number
and a pin, not by a judgement — which is the one thing no session has been able to close in this phase, because it is a
listening call and this round makes the listening call unnecessary.

## What is wrong today

**Measured on this tree**, `cargo run --release -p acid-app --example earcheck-demos` for the RMS and `ffmpeg -af
ebur128=peak=true` for the loudness:

| Demo | Waveform | VOLUME | RMS | LUFS |
|---|---|---|---|---|
| Slow Acid | saw | 0.87 | 0.0700 | −25.0 |
| Hard Techno Acid | saw | 0.95 | 0.0696 | −25.4 |
| Blues | square | 0.47 | 0.0699 | −25.8 |
| Rock | square | 0.44 | 0.0691 | −26.8 |
| Funk | saw | 0.88 | 0.0703 | −25.7 |
| Fast Acid | saw | 0.86 | 0.0700 | −25.7 |
| **Acid Jazz** | **square** | **0.90** | **0.2705** | **−14.0** |

**Six demos sit within 0.2 dB of each other; Acid Jazz sits 11.7 dB above all six**, on every one of its eight bars — the
fills included, at 0.199–0.307 — so it is the patch and not one loud pattern. Fast Acid, which the phase 8 handover named as
the suspect, is dead centre of the pack.

**The cause is one knob pair, not the note line.** Acid Jazz is the only square-wave demo left at a saw-wave `VOLUME`: the
other two squares are at 0.47 and 0.44. The voice ear check measures the two knobs separately —
`01-default` (saw, RMS −32.64 dBFS) against `15-square` (−28.00) is **+4.6 dB**, and `11-decay-short` (−33.30) against
`12-decay-long` (−27.12) is **+6.2 dB** — which is 10.8 of the 11.7 dB, and Acid Jazz is the one demo that takes both.

**Nothing notices.** There is no level test for the demos, and the only code that can render one lives in
`examples/earcheck-demos.rs`, an example binary no test can call. A test that retyped that render loop would be a second
hand-kept copy of it — this repository's own most-paid-for bug class.

**`EAR_TESTING.md` says three things this tree contradicts.** Its demo table asks the listener to hear "kick four to the
floor" from WAVs that contain **no drums at all** (`render` walks `demo.state.bank` and never touches `Demo.drums`); its
coverage table still calls the sequencer, the wiring, the master, MIDI and release "pending"; and *What is true today but is
not a bug* says gain staging to a −14 dBFS target is "Task 46, not yet done" when Task 46 shipped at −17 dBFS.

## The design

### The render moves into the crate

The render is the thing the test needs and the example needs, so it lives where both can reach it:

```rust
// acid-app/src/demo_render.rs
pub const SAMPLE_RATE: f32 = 48_000.0;
pub const BLOCK: usize = 256;

pub struct Bar { pub peak: f32, pub rms: f32 }
pub struct Rendered { pub samples: Vec<f32>, pub per_pattern: Vec<Bar> }

/// Every pattern of a demo's bank, one bar each, into one take: the demo as the pattern knob plays it.
pub fn render(demo: &Demo) -> Rendered;
```

`bar_samples`, `engine_for` and `file_name` move with it. `examples/earcheck-demos.rs` keeps the printing and the WAV writer
and calls `demo_render::render`, so the ear check and the test cannot disagree about what a demo sounds like.

`engine_for` is a `match` on `knobs.waveform` over four `Waveform` variants — written out in full, with `_` only where it
already is (`naming no variant`), because the crate's rule is that a catalogue is matched exhaustively.

### The target

```rust
// acid-app/src/demo_render.rs
/// The level the seven demos are mixed to, as a linear RMS over a whole take: 0.070 is −23.1 dBFS.
pub const LEVEL_RMS: f32 = 0.070;

/// How far a demo may sit from `LEVEL_RMS` either way. Wide enough that a patch's own density can move a demo a decibel,
/// narrow enough that a demo twice as loud is caught.
pub const LEVEL_TOLERANCE_DB: f32 = 1.5;

/// Whether a rendered take is at the level the demos are mixed to.
pub fn at_level(rms: f32) -> bool;
```

`LEVEL_RMS`'s comment records where the number comes from: six of the seven measured 0.0691–0.0703 on the tree that set it.

### The one number that moves

Acid Jazz's `volume`: **0.90 → 0.46**. Gain is `param::master_volume(k) = k²`, applied after the limiter and the drive, so
the output scales linearly and the arithmetic is exact: the ratio needed is `0.070 / 0.2705 = 0.2588`, and
`0.90 × √0.2588 = 0.4578`. It lands beside its two square siblings (0.47, 0.44), and its peak follows to `0.651 × 0.2588 =
0.168` — Blues' is 0.175 and Rock's 0.170.

Nothing else about the patch moves. It stays a square, its `DECAY` stays 0.70, its line is untouched: this round changes a
mix level, not a sound.

## Tests that make it safe

- **`tests/demo_levels.rs` — `every_demo_renders_at_the_level_the_pack_is_mixed_to`.** Render all seven, assert `at_level`,
  and name the demo, its RMS and its distance from the target in the message. **Fails today**: Acid Jazz at +11.7 dB.
- **`tests/demo_levels.rs` — `every_demo_renders_eight_bars_of_one_bar`.** Eight patterns, and each one is a bar of the
  demo's tempo — pins the render's shape, so a level computed over the wrong number of bars cannot pass.
- **`tests/demo_levels.rs` — `the_band_catches_a_take_twice_as_loud`.** `at_level(0.070)` true, `at_level(0.035)` and
  `at_level(0.140)` false — the predicate itself, so a band that accepts everything cannot make the first test green.
- **The example's own output is Task 1's proof.** After the render moves, the six unchanged demos must print exactly the
  numbers in the table above, to the digit, and Acid Jazz must print `rms 0.0700 peak 0.168`.
- **`./docs/guide/check.sh`** — not touched: no page of the book states a demo's `VOLUME`, and this round moves no face.

## Tasks

### Task 1 — the render moves into the crate

**Files:** create `rust/crates/acid-app/src/demo_render.rs`; modify `rust/crates/acid-app/src/lib.rs`,
`rust/crates/acid-app/examples/earcheck-demos.rs`.

**Interfaces:** produces `demo_render::{render, Rendered, Bar, SAMPLE_RATE, BLOCK, bar_samples, engine_for, file_name}`;
consumes `demo::Demo`, `acid_core::analysis`, `acid_core::engine::Engine`.

- [ ] **Step 1** Move the render, `bar_samples`, `engine_for` and `file_name` out of the example into `demo_render`; add
      `pub mod demo_render;` to `lib.rs`; the example calls them.
- [ ] **Step 2** Run `cargo run --release -p acid-app --example earcheck-demos` and compare its seven lines against the table
      above: every number identical. This is a refactor, so the proof is that nothing moved.
- [ ] **Step 3** Gates and commit — `-m "refactor(demo): one render path for the ear check and a test"`.

### Task 2 — the level test, and the one number

**Files:** modify `rust/crates/acid-app/src/demo_render.rs` (`LEVEL_RMS`, `LEVEL_TOLERANCE_DB`, `at_level`),
`rust/crates/acid-app/src/demo.rs` (Acid Jazz's `volume`); create `rust/crates/acid-app/tests/demo_levels.rs`.

**Interfaces:** produces `demo_render::{LEVEL_RMS, LEVEL_TOLERANCE_DB, at_level}`; consumes Task 1's `render`.

- [ ] **Step 1** Write the three tests above and the two constants and `at_level` they need.
- [ ] **Step 2** Run `cargo test -p acid-app --test demo_levels` and watch the first test fail on Acid Jazz — expected
      output: `Acid Jazz renders at 0.2705, 11.74 dB above 0.0700`.
- [ ] **Step 3** Change Acid Jazz's `volume` to `0.46` and nothing else.
- [ ] **Step 4** Run the test file, then the workspace; re-run the example and read its printed numbers.
- [ ] **Step 5** Gates and commit — `-m "fix(demo): Acid Jazz is mixed to the level the pack is mixed to"`.

### Task 3 — the ear check's document says what is true

**Files:** modify `EAR_TESTING.md`; modify `plans/phase 8/00-phase-8.md` (its `State:` line and the round list).

- [ ] **Step 1** The demo table gains the line that matters: these WAVs are the **bass line only** — `render` walks
      `demo.state.bank` and never touches `Demo.drums` — so the kick, hats and ride the table asks about are judged in the
      app (Route 1), not from the files. Keep what each demo's line is for.
- [ ] **Step 2** The table gains each demo's measured level from Task 2's run, so the next session reads the numbers instead
      of re-deriving them, and the paragraph that says a sparser 1/32 line "is quieter by nature" is corrected: the pack is
      level, and Acid Jazz was the outlier because of its waveform and its `VOLUME`.
- [ ] **Step 3** *What is true today but is not a bug* loses "gain staging … not yet done" (Task 46 shipped, −17 dBFS) and the
      note that the sequencer, knobs and MIDI are still to come — all four are built. The coverage table's pending rows
      become what they are now.
- [ ] **Step 4** Gates and commit — `-m "docs: the ear check says what the demos render at, and that it is the line only"`.


### Task 4 — the demo songs are piped out as three takes each

**Files:** modify `rust/crates/acid-app/src/demo_render.rs` (`render_line`, `render_drums`, `render_together`, `rack_of`,
`render_rack`), `rust/crates/acid-app/examples/earcheck-demos.rs` (three files per demo), `rust/crates/acid-app/tests/demo_levels.rs`;
modify `EAR_TESTING.md`.

**Interfaces:** produces `demo_render::{render_line, render_drums, render_together}` (replacing `render`); consumes `Rack`,
`DeviceKind`, `Transport`, `Mixer`, `kits::factory_kit`, `Demo::drums`.

- [ ] **Step 1** Write the failing tests: every part is eight bars of the demo's tempo, every bar of every part is audible, and a
      demo's song carries more than its line and is not its drum take. The first two fail before the parts exist.
- [ ] **Step 2** Split `render` into `render_line` (unchanged `Engine` path, so the level numbers do not move) and the two rack
      takes, which need a machine per bank: the 303 from `Rack::from_saved(&demo.state)`, the drum machine added, given the
      factory kit and the demo's shuffle, and each machine handed its own slot of its own bank.
- [ ] **Step 3** The example writes `<stem>-line.wav`, `<stem>-drums.wav`, `<stem>-song.wav` and prints the level verdict for the
      line only.
- [ ] **Step 4** Mutation check: drop `drums.adopt_kit(kit)` and watch `every_take_of_every_demo_is_audible` fail with
      `Slow Acid's drums bar A1 is silent (rms 0.00000)`.
- [ ] **Step 5** `EAR_TESTING.md`: three files per demo, what each is for, and the measured drum and song levels — including the
      finding below, which is the player's to rule on.
- [ ] **Step 6** Gates and commit — `-m "feat(demo): the ear check pipes out each demo's line, its drums and the two together"`.

**The finding this surfaces, and why it is not fixed here.** The drum part measures 5.2 dB (Blues) to 9.1 dB (Fast Acid) above the
line, and all fourteen drum and song takes peak at exactly `0.980` — `limiter::CEILING` — so a loaded demo drives the master limiter
into gain reduction on every kick. Whether that is the mix the demos want is a listening judgement; the ceiling contact is a
gain-staging defect with a number behind it. Either way it needs a target for a demo's drum mix, which is the player's to set, so
this round prints and records it and pins nothing.

## Non-goals

- **~~The drum patterns in the demo WAVs.~~** *Lifted by the player on 2026-12-08, mid-branch:* "pipe out the demo songs as part
  of the normal earcheck example — with all machines loaded with the relevant banks … three times: just baseline, just drums, and
  both." Task 4 is that, and the reason it was a non-goal is why it is more than a rename: a demo's two machines are two banks and
  two renderers, so the part needs a rack and the mixer, not one `Engine`. What stays out of scope is a *level* for the drum mix:
  no target has been agreed, so the drum and song takes are measured and printed, and only the line is held to a band.
- **A per-pattern level test.** Bars differ by design — 0.048 to 0.079 within one demo — so the level is the whole take's.
- **LUFS in the gate.** The loudness numbers above are ffmpeg's, quoted in the plan and the doc for the reader; the test
  measures RMS on the render path the assertions already use, with no external tool in `cargo test`.
- **The other six demos' `VOLUME`, the voice's staging, and `param::master_volume`.** The pack is level; the outlier is one.
- **A level for a demo the player writes.** Demos are read-only and built in code; nothing else sets a `VOLUME` from a table.
- **Any face.** No knob position changes on screen except Acid Jazz's `VOLUME` when that demo is loaded, which is the fix.

## Review focus

1. **One render path.** The example must not keep a second copy of the render loop, and `tests/demo_levels.rs` must not
   retype it: the whole point is that the test and the ear check measure the same thing.
2. **The band is not circular.** `at_level` is tested against takes it must reject, and the band's width is argued in its own
   comment. A tolerance that accepts everything passes the suite and proves nothing.
3. **Only one number moves.** Acid Jazz's `volume`, and no other demo, no `SAVE_VERSION`, no save-file field. A demo's
   `VOLUME` is not in any document; it is code in `demo::songs`.
4. **The doc does not overclaim.** `EAR_TESTING.md` must not say the WAVs contain drums, must not keep the stale coverage
   rows, and must not present 0.070 as a product loudness target — it is the demos' own mix level.
## Progress

- **Task 1 — the render moves into the crate.** `acid_app::demo_render` holds `render`, `Rendered`, `Bar`, `bar_samples`,
  `engine_for` and `file_name`; `examples/earcheck-demos.rs` keeps the printing and the WAV writer and delegates. The proof is
  that nothing moved: the example's seven lines before the move and after it are identical to the digit (Slow Acid 16.30 s peak
  0.513 rms 0.0704 brightness 0.071 … Fast Acid 12.67 s peak 0.504 rms 0.0700 brightness 0.101). Workspace 84 targets green,
  clippy `-D warnings`, `fmt --check` (after one `cargo fmt` for two stray blank lines).
  **Ruling:** the level constants and `at_level` were written into Task 1's file and then taken back out, so that the predicate
  could be specified before it existed — Task 2's first run failed to compile (`cannot find function at_level`), the second
  failed on the assertion, and only then was the number changed. Cost if wrong: none, the API lands in Task 2's commit.
- **Task 2 — the level test, and the one number.** `LEVEL_RMS = 0.070`, `LEVEL_TOLERANCE_DB = 1.5`, `at_level(rms)`;
  `tests/demo_levels.rs` with three tests — the pack's level, eight bars of one bar, and the band rejecting a take twice or half
  as loud. RED, and for the right reason: `Acid Jazz renders at 0.2705, +11.74 dB from 0.0700 — the band is +-1.5 dB`. One number
  moves, Acid Jazz's `VOLUME` 0.90 → 0.46, and it is GREEN: the example now prints `Acid Jazz … peak 0.170 rms 0.0707`, beside
  Blues' 0.175/0.0699 and Rock's 0.170/0.0691. Mutation check: putting 0.90 back fails the same test with the same message,
  and restoring 0.46 passes. Workspace 85 targets green, clippy, `fmt`.
  **Ruling:** the plan predicted 0.0700 rms and peak 0.168 by aiming at the target ratio 0.2588; the render gives 0.0707 and 0.170
  because the volume chosen was the *rounded* 0.46, whose ratio is `(0.46/0.90)² = 0.26123` — +0.08 dB over the aim, which moves rms
  and peak by the same factor, exactly as a `k²` gain after the limiter must. (An earlier version of this line blamed the limiter's
  position and a legato envelope; the branch review showed that cannot be the cause, since a gain after the limiter scales peak and
  rms together and they *did* move together.) Cost if wrong: nothing — it lands 0.09 dB from the target inside a 1.5 dB band, and
  the test, not the prediction, holds it there.
- **Task 3 — the ear check's document says what is true.** `EAR_TESTING.md` gains *the WAVs are the bass line only* (with the
  reason: `render` walks `demo.state.bank` and never touches `Demo.drums`, so the kick and ride are heard in the app) and *seven
  demos, one level*, with the seven measured takes. *What is true today* loses the pre-staging "−33 dBFS / Task 46, not yet done"
  and the "sequencer arrives in Phase 05" and "knobs are fixed in the app" notes, all three long since false. The coverage table's
  five `pending` rows become what they are.
  **Ruling:** the table first claimed coverage it did not have — "covered by the demos (…every demo's wrap)" and "the limiter
  tests". Checking `sequencer.rs` and `limiter.rs` showed neither has a test module, so the rows now say built-and-judged-by-ear
  and, for the wrap and the master stages, say plainly that no test asserts it. Cost if wrong: a reader trusts a coverage claim
  that does not exist, which is the doc bug this project treats as a defect.
  **Ruling:** the "a sparser 1/32 line is quieter by nature" paragraph is the phase-8 handover's, not this document's, so the
  handover stands as the historical record and the correction is stated here and in `EAR_TESTING.md` in this round's words.
  Cost if wrong: a later session reads the handover's guess and re-derives 11.7 dB of arithmetic — which is why the numbers are
  now in the doc.
  No guide page moves: no page of the book states a demo's `VOLUME`, and `./docs/guide/check.sh` is not touched by this round.
- **Task 3's rulings, corrected by the branch review.** The review showed the coverage table's two rewritten rows were false in the
  other direction: I had looked for test modules in `acid-core/src/sequencer.rs` and `src/limiter.rs` and missed `crates/acid-core/
  tests/`, which holds `sequencer.rs`, `drive.rs` and `limiter.rs`. The rows now name the tests that exist
  (`position_wraps_at_sixteen_and_stop_closes_the_gate`, `a_twelve_step_pattern_wraps_at_twelve`,
  `the_engine_never_leaves_the_ceiling_with_drive_at_maximum`) and say by ear only where that is still true. The same review found
  the Route 1 paragraph still promised no knobs and a `main.rs` with only RUN/STOP; it now describes the panel that ships.
- **Task 4 — the demo songs are piped out as three takes each.** `render` becomes `render_line` (same `Engine` path, so the level
  numbers did not move) and gains `render_drums` and `render_together`, both through `Mixer` on a rack built from the demo: the 303
  from `Rack::from_saved(&demo.state)`, the drum machine added, given the factory kit and the demo's shuffle, and each machine handed
  its own slot of its own bank. The example writes 21 WAVs — `<demo>-line`, `-drums`, `-song` — and prints a level verdict for the
  line only. `tests/demo_levels.rs` grew to seven tests: three takes × eight bars each, every bar of every take audible, and a
  song that carries more than its line and is not its drum take. Mutation check: dropping `drums.adopt_kit(kit)` fails
  `every_take_of_every_demo_is_audible` with `Slow Acid's drums bar A1 is silent (rms 0.00000)`. Workspace green, clippy, `fmt`.
  **The finding it surfaced, recorded for the player:** the drum part runs 0.1267–0.1988 RMS against the line's 0.0691–0.0707 — 5.2 dB
  (Blues) to 9.1 dB (Fast Acid) above the line — and **all fourteen drum and song takes peak at exactly 0.980**, `limiter::CEILING`,
  so a loaded demo holds the master limiter in gain reduction on every kick. The mix relationship may be right for the music; the
  ceiling contact is gain staging with a number behind it, and either way fixing it needs a target for a demo's drum mix that has not
  been agreed. **Ruling:** this round prints and records it and pins nothing, because a test that enshrined either the current 7.6 dB
  average or any number I invented would turn a decision the player has not made into a suite failure. Cost if wrong: the demos ship
  with the limiter engaged in every take, which is audible and was not fixed here — the round that levels the demos' drum mix sets the
  target.
- **Task 4's own numbers, corrected by the review:** "catching every kick" was more than a peak measurement supports — a peak at
  `limiter::CEILING` proves the limiter engaged in that take, not that every hit was caught. The prose now says the limiter is engaged
  in every drum and song take and the loudest hits are the ones being caught.

### Branch review — a subagent that wrote none of it

Two passes. The **first reviewer had no shell** and could not obtain the diff, so it answered from the working tree and said so; per
`AGENTS.md` that is a review that did not happen, so a review package was written
(`.superpowers/sdd/07-the-demos-are-level/review-1a7bd49..f4176d2.diff`) and a **second reviewer read the whole diff plus both
plans**. Verdict **Yes, with fixes**: one P1 and nine P2. What was done:

- **P1 — the level band was still unpinned, and two comments claimed a pin that did not exist.** My probes were written as
  `at(LEVEL_TOLERANCE_DB ∓ 0.1)`, which holds for *every* value the constant could take: set it to 5.0 and the suite stayed green.
  Fixed with literal probes — ±1.4 dB in band, ±1.6 dB out — plus `assert_eq!(LEVEL_TOLERANCE_DB, 1.5)`, so widening or narrowing the
  band is now a test failure. The two comments that claimed a pin were rewritten to describe what the test does.
- **P1 — the example's module doc still described one file per demo and "the take is the acid bank only".** The loop had been rewritten
  and its head had not, so the file a player reads before running the ear check contradicted the code in the same branch. Rewritten:
  three takes, 21 files, what each is, and what is pinned versus printed.
- **P2 fixed:** `EAR_TESTING.md`'s "the seven demos … play with their drums" was one action the app does not have — a demo row applies to
  the machine the panel shows; the headless rack re-spelled `kits::fill_if_silent` instead of calling it, and now calls it; the block
  arithmetic was written twice and is now `render_one_bar`; the audibility floor `0.002` was written twice and is now
  `demo_render::AUDIBLE_RMS`; "the numbers printed beside each line are the numbers the suite asserts on" was true only of the line and
  now says so; the Task 2 ruling's explanation of 0.0707/0.170 was wrong (a `k²` gain after the limiter moves rms and peak by the same
  factor — the rounding 0.4578 → 0.46 is the whole story) and is corrected above.
- **P2 — the drum grooves' slot order was untested.** The first test written for it was thrown away twice, and both attempts are worth
  recording because each looked green for the wrong reason: a per-bar distinctness check passes even when every slot plays groove 0 (a
  drum voice decays across the bar line, so no two bars are ever equal), and a *swap* of slots 0 and 7 passes too (a slot-ignoring
  render still sees a different groove at slot 0). What replaced them reproduces slot 0's groove in slot 7 and requires the take to
  change — mutation-checked: `demo.drums[0]` for every slot fails with `Fast Acid's drum take ignored which groove each slot plays`. A
  swap of two grooves in the real bank is still not caught, and the test says so in its own comment rather than implying coverage.
- **P2 — the tip's painting was untested, and the deferral was not in plan 08.** The reviewer showed the deferral's reason did not hold
  (`tests/common/mod.rs`'s hover helper and `layout::strip_cells` were already there, and round 06 pinned card keys the same way), so
  `tips_live::the_strip_cell_says_it_drags_as_well_as_clicks` was added: it hovers the strip's first cell through five real frames and
  asserts the painted tooltip names both jobs. Mutation-checked — with the old sentence it fails with
  `the click is not named: "DEVICE\nPuts that device on the panel: …"`.
- **P2 — the headless rack differs from a real demo load in one way that is recorded rather than fixed:** it publishes each groove with
  `state.set_pattern` and leaves the drum device's *bank* on the starter bank. The audio is identical (the renderer reads
  `state.pattern`), so the takes are faithful; the rack is not literally "the demo loaded". A round that matches the app's two-step load
  is not worth its cost for an ear-check tool.
- **P2 not fixed, with reasons:** `Rendered`/`Bar` derive nothing (a failing test cannot print one) — cosmetic, and adding `Debug` to
  satisfy a note no test needs is churn; the demo `WAV`s are written for seven demos every run (≈4 s release, ≈3 s in the test) — fine
  at this size, and a cached fixture would be a second source of truth.
