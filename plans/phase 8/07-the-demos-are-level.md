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

## Non-goals

- **The drum patterns in the demo WAVs.** The example renders the acid bank; putting the drums in is a second render path and
  a different question (a demo's *mix*), and `EAR_TESTING.md` says where the drums are judged instead.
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
  **Ruling:** the plan predicted 0.0700 rms and peak 0.168 from the `k²` arithmetic; the render gives 0.0707 and 0.170, because
  the limiter sits *before* the volume and a legato square's steps overlap. Cost if wrong: nothing — it lands 0.09 dB from the
  target inside a 1.5 dB band, and the test, not the prediction, is what holds it there.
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
