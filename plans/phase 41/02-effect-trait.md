# `trait Effect` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: `superpowers:executing-plans`, one commit per task, gates green between each, and
> a subagent review of the branch at the pull request (`AGENTS.md`). The repo executes each plan task in a fresh subagent
> (`AGENTS.md` § "Executing a plan task in a subagent").

**Goal:** Extract the audio effects' common shape into a compiler-checked `trait Effect` in `acid-core`, keep the mixer's
`Engine` enum as zero-cost dispatch that delegates to it, and table-drive `EffectKind`'s declarative metadata — with no change to
a rendered byte or a saved byte.

**Architecture:** The eight audio effects already share a de-facto interface (`set`/`process`/`is_silent`/`clear`) that differs
only at two edges — the compressor takes a sidechain `key`, the pump takes a `beat` — and in the delay's knob→seconds mapping. A
`trait Effect` makes the contract explicit; a small `EffectCtx` carries the two edge inputs so `process` has one signature. The
concrete structs keep their existing methods, and the trait impls delegate to them, so the per-effect tests are the proof that
nothing moved. The `Engine` enum stays; its `match` arms become uniform one-line trait calls.

**Tech Stack:** Rust; `acid-core` (DSP) and `acid-app` (mixer/UI); the `catalogue!` precedent in
`acid-app/src/ui/tips.rs`; `Beat` lives in `acid-core/src/pump.rs`.

**Spec:** [`plans/phase 41/01-effect-and-instrument-traits.md`](../phase%2041/01-effect-and-instrument-traits.md)

## Global Constraints

- Gates green after every task: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check` (from `rust/`), and `./docs/guide/check.sh` only when a page moves (none should).
- No allocation, lock, or per-block scan on the render path: `rust/crates/acid-app/tests/no_alloc.rs` stays green, and no
  `iter().position(..)` lands anywhere a block calls it.
- `SAVE_VERSION` does not move in this round; `rust/crates/acid-app/tests/persist.rs` pins the same bytes.
- The trait is audio-only. The three MIDI effects (`MidiDelay`/`Chord`/`Arpeggiator`) stay on `midi_fx` and are untouched.
- The eight concrete effect structs keep their current `set`/`process`/`is_silent`/`clear` method signatures; the per-effect
  tests in `acid-core/tests/` are the purity proof and may not change.
- The `Engine` enum in `acid-app/src/audio/mixer.rs` stays an enum (no `Box`, no `dyn`).

## Review Focus

1. **`EffectKind::ALL` order is the save-file order.** `index()` is the stored number, and the kind's doc comment says
   "appended at 6/7/8/9/10" — a reorder quietly re-means every saved song's slots. Task 7 adds
   `the_saved_effect_numbers_do_not_move`, which pins the eleven numbers in values (the shape `Scale` and `Drum` use in phase 9).
2. **The delay's `knobs[0]` is seconds, not a knob position.** `EffectParams.knobs[0]` for a delay holds the already-resolved
   seconds the mixer computed from the `TIME` knob and `bpm`. A mixup here changes the echo time with a green suite; the existing
   `acid-core/tests/delay.rs` (drives the concrete `set` with seconds) plus the mixer's `delay_seconds` call are the two halves of
   the guard. Task 6 keeps the `delay_seconds` computation in the mixer's delay arm.
3. **The compressor's `key` and the pump's `beat` must still reach `process`.** A silent default (empty key / zero beat) would
   change the sound. Task 6 builds `EffectCtx { key, beat }` once per block and passes it; Tasks 4 and 5 read it in their impls.
4. **The trait must not introduce `dyn` or `Box`.** The `Engine` enum holds the concrete structs inline; the trait is only a
   contract, never a `&mut dyn Effect`. Task 6 is where a wrong `dyn` would appear.
5. **`is_silent`/`clear` are part of the contract.** Every effect has them; the trait requires them so a new effect cannot forget.
   The existing tests (`reverb` bypass silence, `phaser` clear-then-silence) are the proof they still exist and behave.

---

## File Structure

- Create: `rust/crates/acid-core/src/effect.rs` — `trait Effect`, `EffectParams`, `EffectCtx`.
- Modify: `rust/crates/acid-core/src/lib.rs` — `pub mod effect;`.
- Modify: `rust/crates/acid-core/src/{reverb,chorus,shaper,phaser,crush,delay,compressor,pump}.rs` — `impl Effect` each.
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` — `Engine`'s `set`/`process`/`is_silent`/`clear` delegate to the trait.
- Modify: `rust/crates/acid-app/src/effects.rs` — `EffectKind`'s declarative metadata becomes a table.
- Test: an inline `#[cfg(test)] mod tests` appended to `rust/crates/acid-app/src/effects.rs` — the save-order pin.

---

### Task 1: The trait contract

**Files:**
- Create: `rust/crates/acid-core/src/effect.rs`
- Modify: `rust/crates/acid-core/src/lib.rs`

**Interfaces:**
- Produces `trait Effect`, `struct EffectParams`, `struct EffectCtx<'a>` exactly as below; `EffectParams` is `Copy + Clone +
  Default`. `Beat` is re-used from `crate::pump`.

```rust
// acid-core/src/effect.rs
use crate::pump::Beat;

/// A slot's controls, already resolved by the mixer. A delay's `knobs[0]` is seconds, not a knob
/// position; every other effect's `knobs` are the raw positions the column draws.
#[derive(Copy, Clone, Default)]
pub struct EffectParams {
    pub on: bool,
    pub knobs: [f32; 3],
    pub switches: [bool; 2],
}

/// The non-signal inputs a block's `process` may read.
pub struct EffectCtx<'a> {
    /// The sidechain signal — empty for every kind but a keyed compressor.
    pub key: &'a [f32],
    /// The rack's beat clock — read only by a pump.
    pub beat: Beat,
}

/// The contract an insert/rack audio effect implements. The concrete structs keep their own
/// `set`/`process`/`is_silent`/`clear` methods; these impls delegate to them, so the existing
/// per-effect tests stay green.
pub trait Effect {
    fn set(&mut self, p: &EffectParams);
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx);
    fn is_silent(&self) -> bool;
    fn clear(&mut self);
}
```

- [ ] **Step 1:** Create `acid-core/src/effect.rs` with the types and trait above; add `pub mod effect;` to
  `acid-core/src/lib.rs` beside the other `pub mod` lines.

- [ ] **Step 2:** Verify it compiles.

Run: `cd rust && cargo check -p acid-core`
Expected: exit 0, no warnings (clippy `-D warnings` stays clean in Task 8's gates).

- [ ] **Step 3:** Commit.

```bash
git add rust/crates/acid-core/src/effect.rs rust/crates/acid-core/src/lib.rs
git commit -m "feat(core): the Effect contract — one signature for an audio effect"
```

---

### Task 2: `impl Effect` for the five uniform effects

**Files:**
- Modify: `rust/crates/acid-core/src/reverb.rs`, `chorus.rs`, `shaper.rs`, `phaser.rs`, `crush.rs`

**Interfaces:**
- Consumes `Effect`, `EffectParams`, `EffectCtx` from Task 1.
- Produces `impl Effect for {Reverb, Chorus, Shaper, Phaser, Crush}`. Each delegates exactly:

```rust
impl Effect for Reverb {
    fn set(&mut self, p: &EffectParams) {
        self.set(p.on, p.knobs[0], p.knobs[1], p.knobs[2]); // inherent method: 4 args
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], _ctx: &EffectCtx) {
        self.process(input, out_l, out_r); // inherent method: 3 args
    }
    fn is_silent(&self) -> bool { self.is_silent() } // inherent method wins by precedence
    fn clear(&mut self) { self.clear() }
}
```

(For `Chorus`/`Shaper`/`Phaser`/`Crush` the bodies are identical with their own type name.)

- [ ] **Step 1:** Add the five impls. Note in a comment that `self.set(...)`/`self.process(...)`/`self.is_silent()` inside an
  impl resolve to the *inherent* method (inherent wins; the arg counts differ where the names are shared), so these delegate, they
  do not recurse.

- [ ] **Step 2:** Run the five effects' tests unchanged — the purity proof.

Run: `cd rust && cargo test -p acid-core --test reverb --test chorus --test shaper --test phaser --test crush`
Expected: all pass, and `git diff` shows no change to any `tests/*.rs`.

- [ ] **Step 3:** Commit.

```bash
git add rust/crates/acid-core/src/reverb.rs rust/crates/acid-core/src/chorus.rs rust/crates/acid-core/src/shaper.rs rust/crates/acid-core/src/phaser.rs rust/crates/acid-core/src/crush.rs
git commit -m "refactor(core): the five uniform effects implement Effect"
```

---

### Task 3: `impl Effect` for Delay

**Files:**
- Modify: `rust/crates/acid-core/src/delay.rs`

**Interfaces:**
- Consumes `Effect` from Task 1. The delay's concrete `set` is `set(&mut self, on: bool, seconds: f32, feedback: f32,
  tone: f32, ping_pong: bool)`; `p.knobs[0]` is already seconds.

```rust
impl Effect for Delay {
    fn set(&mut self, p: &EffectParams) {
        self.set(p.on, p.knobs[0], p.knobs[1], p.knobs[2], p.switches[1]); // knobs[0] is seconds
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], _ctx: &EffectCtx) {
        self.process(input, out_l, out_r);
    }
    fn is_silent(&self) -> bool { self.is_silent() }
    fn clear(&mut self) { self.clear() }
}
```

- [ ] **Step 1:** Add the impl.
- [ ] **Step 2:** Run `cd rust && cargo test -p acid-core --test delay`. Expected: all pass.
- [ ] **Step 3:** Commit: `git add rust/crates/acid-core/src/delay.rs && git commit -m "refactor(core): Delay implements Effect"`.

---

### Task 4: `impl Effect` for Compressor

**Files:**
- Modify: `rust/crates/acid-core/src/compressor.rs`

**Interfaces:**
- Consumes `Effect` from Task 1. The concrete `set` is `set(&mut self, on: bool, thresh: f32, ratio: f32, release: f32,
  fast: bool)`; the concrete `process` is `process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32])`.

```rust
impl Effect for Compressor {
    fn set(&mut self, p: &EffectParams) {
        self.set(p.on, p.knobs[0], p.knobs[1], p.knobs[2], p.switches[0]); // switches[0] is FAST
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx) {
        self.process(input, ctx.key, out_l, out_r); // ctx.key is the sidechain, or empty for SELF
    }
    fn is_silent(&self) -> bool { self.is_silent() }
    fn clear(&mut self) { self.clear() }
}
```

- [ ] **Step 1:** Add the impl.
- [ ] **Step 2:** Run `cd rust && cargo test -p acid-core --test compressor`. Expected: all pass.
- [ ] **Step 3:** Commit: `git add rust/crates/acid-core/src/compressor.rs && git commit -m "refactor(core): Compressor implements Effect"`.

---

### Task 5: `impl Effect` for Pump

**Files:**
- Modify: `rust/crates/acid-core/src/pump.rs`

**Interfaces:**
- Consumes `Effect` from Task 1. The concrete `set` is `set(&mut self, on: bool, intensity: f32, offset: f32, makeup: f32)`;
  the concrete `process` is `process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], beat: Beat)`.

```rust
impl Effect for Pump {
    fn set(&mut self, p: &EffectParams) {
        self.set(p.on, p.knobs[0], p.knobs[1], p.knobs[2]);
    }
    fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32], ctx: &EffectCtx) {
        self.process(input, out_l, out_r, ctx.beat); // the beat arrives with the block
    }
    fn is_silent(&self) -> bool { self.is_silent() }
    fn clear(&mut self) { self.clear() }
}
```

- [ ] **Step 1:** Add the impl.
- [ ] **Step 2:** Run `cd rust && cargo test -p acid-core`. Expected: all pass (Pump has no dedicated test; the mixer exercises
  it in Task 6).
- [ ] **Step 3:** Commit: `git add rust/crates/acid-core/src/pump.rs && git commit -m "refactor(core): Pump implements Effect"`.

---

### Task 6: The mixer's `Engine` delegates to the trait

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs`

**Interfaces:**
- Consumes `Effect`, `EffectParams`, `EffectCtx` from Task 1 and the eight impls from Tasks 2–5.
- `Engine::set` keeps its signature `fn set(&mut self, slot: &ResolvedSlot, bpm: f32)`; each arm now builds one `EffectParams`
  and calls the trait `set` (`e.set(&params)`). Only the delay arm does extra work — it computes `seconds = delay_seconds(
  slot.knob(0), slot.switch(0), bpm, delay.max_seconds())` first and puts it in `knobs[0]`, exactly as the current body does.
- `Engine::process` keeps its signature `fn process(&mut self, input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32],
  beat: Beat)`; it builds one `let ctx = EffectCtx { key, beat };` before the match and each arm calls
  `e.process(input, out_l, out_r, &ctx)`.
- `Engine::is_silent` and `Engine::clear` arms call `e.is_silent()` / `e.clear()` (unchanged bodies — they were already
  uniform).
- `Engine::kind`, `Engine::is_delay`, `Engine::take_line` and `build_engine` are unchanged (they are about the enum and the
  catalogue, not the DSP contract).

- [ ] **Step 1:** Rewrite `Engine::set` and `Engine::process` to delegate to the trait; leave the other four methods as they are.
- [ ] **Step 2:** Run the mixer and no-alloc tests — the proof the audio path is unchanged.

Run: `cd rust && cargo test -p acid-app --test mixer --test no_alloc`
Expected: all pass; `no_alloc` proves nothing allocates on the path.

- [ ] **Step 3:** Run `cd rust && cargo test --workspace`. Expected: green (the pump is exercised end-to-end here).
- [ ] **Step 4:** Commit: `git add rust/crates/acid-app/src/audio/mixer.rs && git commit -m "refactor(mixer): Engine arms call the Effect trait"`.

---

### Task 7: `EffectKind`'s declarative metadata becomes a table

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs`
- Test: a `#[cfg(test)] mod tests` appended to `rust/crates/acid-app/src/effects.rs`, beside the catalogue it guards.

**Interfaces:**
- Consumes nothing from earlier tasks; this is metadata, independent of the trait.
- The *declarative* per-kind data — `ALL` order, `label`, `knobs`, `switches`, `launch`, `says`, `is_midi`, `resets_knobs`,
  `routable` — becomes one table per kind, emitted by a `catalogue!`-style macro after the precedent in `ui/tips.rs`. The enum,
  `ALL`, and those methods are generated from the table, so a new kind is one row.
- `index`/`from_index` stay derived from `ALL` (they already are).
- The *logic-bearing* methods — `midi_setting`, `snap_knob`, `offered_for` — stay as explicit matches where their bodies carry
  computation (they construct `midi_fx::Setting`s and detent-map knobs); only their flag halves (`is_midi` for `offered_for`) move
  into the table if a row can carry them. `launch`'s delay/arpeggiator positions call `position_of`/`detent_position`, which are
  not `const fn`; the table row may carry a `launch` closure or those rows stay a small match — the implementer's call, but the
  values must be byte-identical.
- `EffectKind::ALL`'s order and `DEFAULT_SLOTS` must not move.

- [ ] **Step 1:** Write the pin test — it pins today's saved numbers in values. Put it in `#[cfg(test)] mod tests` at the bottom of `effects.rs`.

```rust
#[test]
fn the_saved_effect_numbers_do_not_move() {
    use super::EffectKind as K;
    let expect = [
        (K::Reverb, 0usize), (K::Delay, 1), (K::Chorus, 2), (K::Drive, 3), (K::Phaser, 4),
        (K::Crush, 5), (K::Compressor, 6), (K::Pump, 7), (K::MidiDelay, 8), (K::Chord, 9),
        (K::Arpeggiator, 10),
    ];
    for (kind, n) in expect {
        assert_eq!(kind.index(), n, "{kind:?} is saved as {n}");
    }
}
```

- [ ] **Step 2:** Run it to confirm it **passes** against today's hand-written `ALL` — it is a pin, not a behaviour change. It
  must pass now; a reorder in Step 3 makes it fail, which is the guard.
- [ ] **Step 3:** Convert the declarative methods to the table, keeping `ALL`'s order and every string/value byte-identical. Keep
  `midi_setting`/`snap_knob`/`offered_for` as matches (or table + overlay) as above.
- [ ] **Step 4:** Run `cd rust && cargo test -p acid-app` and confirm the new test passes and no other effect test's assertion
  changed.
- [ ] **Step 5:** Commit: `git add rust/crates/acid-app/src/effects.rs && git commit -m "refactor(effects): one table holds each kind and its words"`.

---

### Task 8: Rename the DRIVE effect to SHAPER on the face

> A deliberate behaviour change — a word the player reads — not part of the pure refactor. Its own test and its guide update.

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs` (the `Drive` row's `label`, in the table Task 7 built)
- Test: the `#[cfg(test)]` module in `effects.rs`
- Modify: `docs/guide/src/25-the-effects.md`, `docs/guide/src/20-reference.md`, `docs/guide/src/24-the-mixer.md`
- Modify: `docs/guide/check.sh`

**Interfaces:**
- `EffectKind::Drive.label()` returns `"SHAPER"` (was `"DRIVE"`). This one string is the word in the column heading and the
  picker's rows, so the whole face follows.
- **Unchanged, on purpose:** the first *knob* stays `DRIVE` (it is the gain-into-clip parameter; the heading `SHAPER` makes the
  distinction); the enum variant stays `EffectKind::Drive`; the engine's per-sample `drive::Drive` stage and the guide's "the
  303's own `DRIVE` stage" sentence stay `DRIVE` (that is the engine, not this effect). The saved number is the variant's
  position in `ALL`, untouched — no `SAVE_VERSION` bump.

- [ ] **Step 1:** Change the label to `"SHAPER"`; add `assert_eq!(EffectKind::Drive.label(), "SHAPER")` to the test module.
- [ ] **Step 2:** Update the guide: the effect *name* in `25-the-effects.md` (the summary-table row, the `### DRIVE` heading, the
  `INSERT` list) and the effect lists in `20-reference.md` and `24-the-mixer.md` become `SHAPER`; the first *knob* `DRIVE` and
  the "303's own `DRIVE` stage" sentence stay `DRIVE`.
- [ ] **Step 3:** In `docs/guide/check.sh`, change `'DRIVE'` to `'SHAPER'` in the effect-name fact list.
- [ ] **Step 4:** If `docs/guide/src/img/effect-picker.png` shows the word `DRIVE`, retake it per `docs/guide/src/img/README.md`'s
  recipe and update the README row; if it does not show it, note "no retake" in `## Progress`.
- [ ] **Step 5:** Run the gates and the book check.

Run: `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`, then
`cd .. && ./docs/guide/check.sh`
Expected: all green, `guide: ok`.

- [ ] **Step 6:** Commit: `git commit -m "feat(effects): the DRIVE effect is SHAPER on the face"`.

---

### Task 9: Gates and the branch review

- [ ] **Step 1:** Run the full gate.

```bash
cd rust
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check
```

Expected: all green.

- [ ] **Step 2:** Confirm purity. `git diff main...HEAD` shows only the trait, the eight impls, the mixer arms, and `effects.rs`;
  no `tests/*.rs` assertion changed; `tests/persist.rs` untouched and `SAVE_VERSION` unmoved.

- [ ] **Step 3:** Dispatch a fresh subagent to review the branch against this plan and the spec
  (`AGENTS.md` § "Review at the pull request"). It reports; the executor applies its findings, records them here, and re-runs the
  gates.

- [ ] **Step 4:** Record the review's findings and the fix in `## Progress` below.

---

### Task 10: The slot effects get their own folder (pure move, after round 1)

> A follow-on to the round-1 branch, not part of it — a pure file move done after the branch merges, so the round-1 review sees
> the trait refactor without the churn of a reorganisation. Its own gates, its own commit.

**Files:**
- Create: `rust/crates/acid-core/src/effects/mod.rs`
- Move: `rust/crates/acid-core/src/{reverb,delay,chorus,shaper,phaser,crush,compressor,pump}.rs` → `rust/crates/acid-core/src/effects/`
- Modify: `rust/crates/acid-core/src/lib.rs`

**Interfaces:**
- `effects/mod.rs` declares the eight submodules and re-exports their public items.
- `lib.rs` replaces the eight `pub mod {reverb,delay,…};` lines with `pub mod effects;` and adds crate-root
  `pub use effects::{reverb, delay, chorus, shaper, phaser, crush, compressor, pump};` so the existing paths
  `acid_core::reverb::Reverb` (and so on) keep resolving — **zero caller changes**.
- **Not moved** (they are not slot effects and would be mislabelled under `effects/`): `eq.rs` (strip/master EQ), `drive.rs` and
  `limiter.rs` (the 303 engine's per-sample output drive and limiter, built by `engine.rs`), `filter.rs` (the shared
  ladder/multimode filter, used by the voice, drums and FM), `midi_fx.rs` (the note-path effects).

- [ ] **Step 1:** `git mv` the eight files into a new `rust/crates/acid-core/src/effects/` directory; write `effects/mod.rs`;
  update `lib.rs` with `pub mod effects;` plus the eight root re-exports.

- [ ] **Step 2:** Prove it is pure.

Run: `cd rust && cargo test --workspace`
Expected: green, and `git diff main...HEAD` shows only the file renames and the `lib.rs`/`effects/mod.rs` lines — no `use` changed
in any caller, no assertion changed.

- [ ] **Step 3:** Run `cd rust && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`. Expected: green.

- [ ] **Step 4:** Commit: `git commit -m "refactor(core): the slot effects live in one effects folder"`.

## Progress

- [x] Task 1 — `trait Effect`, `EffectParams`, `EffectCtx` landed in `acid-core/src/effect.rs`; `pub mod effect;` added; `cargo check -p acid-core` green (b1248c7).
- [x] Task 2 — `impl Effect` for `Reverb`/`Chorus`/`Shaper`/`Phaser`/`Crush` delegating to their inherent methods; five test binaries green and no test file changed (c9a4417).
- [x] Task 3 — `impl Effect for Delay` delegating to its inherent 5-arg `set` (knobs[0] is seconds, switches[1] is ping_pong); `cargo test -p acid-core --test delay` green, 10/10 (ffb681d).
- [x] Task 4 — `impl Effect for Compressor` delegating to its inherent 5-arg `set` (switches[0] is FAST) and 4-arg `process` (ctx.key is the sidechain); `cargo test -p acid-core --test compressor` green, 8/8 (d6d314b).
- [x] Task 5 — `impl Effect for Pump` delegating to its inherent 4-arg `set` and `process(input, out_l, out_r, beat)` (ctx.beat is the clock); `cargo test -p acid-core` green, no dedicated test file changed (f00b047).
- [x] Task 6 — the mixer's `Engine::set`/`process` arms delegate to the trait; each `set` arm builds one `EffectParams`
  (the delay arm precomputes `seconds` into `knobs[0]` first, `delay_seconds` stays in the mixer) and `process` builds one
  `EffectCtx { key, beat }` before the match; `is_silent`/`clear`/`kind`/`is_delay`/`take_line`/`build_engine` unchanged.
  Ruling: the plan's dot-call form `e.set(&params)`/`e.process(..)` does not compile — the same-named inherent methods shadow
  the trait methods, so the arms use fully-qualified `Effect::set(e, &params)` / `Effect::process(e, .., &ctx)` instead (no `dyn`,
  no `Box`; the enum stays an enum). `cargo test -p acid-app --test mixer --test no_alloc` green (107 + 6) and
  `cargo test --workspace` green (6f46b5c).
- [x] Task 7 — `EffectKind`'s declarative metadata is one `catalogue!`-style table: the enum, `ALL`, and
  `label`/`knobs`/`switches`/`launch`/`says`/`is_midi`/`resets_knobs`/`routable` are generated from one row per kind;
  `index`/`from_index` stay derived from `ALL`. `ALL` stays `[EffectKind; 11]` — a slice would break
  `effect_picker::offered`'s `collect::<Vec<_>>` (out of scope), and the `11` is pinned by the compiler, which rejects a
  table whose length disagrees. `launch`'s delay/MIDI/arpeggiator positions stay `position_of`/`detent_position` calls
  carried in the row as expressions, so no closure or leftover match was needed. `offered_for` now reads the table's
  `is_midi` flag (`if self.is_midi() { !global && kind.accepts_midi_fx() } else { true }`) instead of restating the
  audio/MIDI split; `midi_setting`/`snap_knob` stay explicit matches. Added the pin test
  `the_saved_effect_numbers_do_not_move`; `cargo test -p acid-app`, `cargo clippy -p acid-app --all-targets -- -D warnings`
  and `cargo fmt --check` green, and no other test assertion changed (a973382).
- [x] Task 8 — the `Drive` row's `label` is `"SHAPER"` (the enum variant, the first *knob* `DRIVE` and the engine's
  `drive::Drive` stage stay `DRIVE`); `assert_eq!(EffectKind::Drive.label(), "SHAPER")` added to the pinned test. The guide
  now says `SHAPER` in the summary-table row's first cell, the `### \`SHAPER\`` heading and the `INSERT` paragraph of
  `25-the-effects.md`, and in the effect lists of `20-reference.md` and `24-the-mixer.md`; the knob `DRIVE` and the "303's
  own `DRIVE` stage" sentence stay `DRIVE`. `check.sh`'s fact list pins `SHAPER`. **Screenshot retaken** —
  confirmed `SHAPER` by the player; `img/README.md` records the `Xvfb :170` session (`MIX` 1814,1126 → `TRACK` slot 1 heading 130,840).
  Gates: `cargo fmt`, `cargo test -p acid-app`, `cargo clippy -p acid-app --all-targets -- -D warnings`
  green; `./docs/guide/check.sh` prints `guide: ok`.
- [x] Task 9 — full gates green (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`); purity confirmed (no `tests/*.rs` changed, `SAVE_VERSION` 39 unmoved). Branch reviewed by a subagent that wrote none of it: **OK with notes**. Findings applied — the stale "screenshot retake needed" Progress line reconciled with the confirmed `SHAPER` retake, and `Drive.knobs() == ["DRIVE", "TONE", "BIAS"]` pinned beside the `SHAPER` label (the heading-vs-knob distinction is now guarded). Findings recorded, not changed: the `[EffectKind; 11]` length literal beside the catalogue (the compiler rejects a disagreeing table, and the pin test states the order in values — stable Rust cannot size a `const` array from a macro repetition count, so it stands); the File Structure's `tests/effects_live.rs` typo (fixed — the pin test lives in an inline `#[cfg(test)]` module).
- [x] Task 10 — the eight slot effects moved into `acid-core/src/effects/` (`reverb`, `delay`, `chorus`, `shaper`, `phaser`, `crush`, `compressor`, `pump`); `effects/mod.rs` declares them; `lib.rs` re-exports the modules at the crate root so `acid_core::reverb::Reverb` and the rest resolve unchanged. Pure move: 8 renames at 100% similarity, no caller `use` changed, full gates green.
