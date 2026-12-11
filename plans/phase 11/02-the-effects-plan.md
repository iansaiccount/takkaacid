# The Effects Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Put a 3-band console EQ in every strip and on the master, and a dub delay per strip and one global, on the console phase 10 built — without moving the sound of a session that has not touched them.

**Architecture:** Two new `acid-core` modules (`eq.rs`: three RBJ bands, bypassed at 0 dB; `delay.rs`: a stereo line with a filtered feedback loop, a division catalogue and ping-pong), wired into `Mixer`'s existing strip chain and master chain, with all delay memory laid out in `Mixer::new`. The band becomes three columns (`REVERB | DELAY | EQ`, track row over global row) and the strip's send row splits into four cells.

**Tech Stack:** Rust 2024, `acid-core` (DSP), `acid-app` (egui 0.37 / eframe, cpal, midir, serde), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 11/01-the-effects.md` — read it first. Every value this plan pins (3.2 s / 2 s lines, 120 Hz / 1 kHz / 6 kHz, ±15 dB, 0.95 feedback cap, the 50 ms fade, the six eco divisions) comes from there; where the plan is silent, the spec's *What is left to the builder* is the implementer's.

## Global Constraints

- **The default console is bit-identical to phase 10's output.** Every EQ band at 0.5 (0 dB) is bypassed; both delays are off by default. Pinned twice (Task 3's reference-chain comparison, Task 3's byte fixture).
- **The audio path allocates nothing.** All delay memory — 3.2 s (eco: 2 s) × 2 channels × 9 instances — is laid out in `Mixer::new`; a device add takes a line from the pool that already exists. `tests/no_alloc.rs` stays green, now with the EQ engaged and both delays running.
- **The EQ sits at the top of the strip**, before the pre-fader tap. The **delay sends are always post-fader and post-mute**. The **global EQ sits after every return and before the master fader**.
- **`ON` off fades the delay's return over `REVERB_DYING_MS` (50 ms) and then clears** — not the reverb's instant clear.
- **`SAVE_VERSION` 16**; every new field `#[serde(default)]`; `sanitize` clamps; a v15 file loads at today's sound.
- **Catalogue rules** (`AGENTS.md`): `Effect` is the band's one list; no `_` arm anywhere; every new control has a `tips::Control` entry; no font glyphs; an `egui::Id` is named, never numbered.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`, plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes the spec implies and no single task's tests would otherwise catch. Each has its test named in the task that owns the code.

1. **A default session after the upgrade.** A v15 song opened by a v16 build must be sample-for-sample the sound it was. Owned by Task 3 (reference chain + byte fixture) and Task 10 (the v15 load).
2. **A delay whose time changes under a running tail.** A tempo change or a division turn must bend, not click. Owned by Task 2.
3. **A device removed mid-throw.** Its reverb *and* its delay fade over 50 ms with no click, and neither leaks. Owned by Task 5.
4. **Eco toggled on a session that is playing.** The stream reopens; nothing allocates on the audio path; the panel stops offering `1/2`. Owned by Task 7.
5. **A one-device first run.** Three columns, six rows and four send cells still draw and hit-test at 0.65×. Owned by Task 6.

---

### Task 1: The EQ

**Files:**
- Create: `rust/crates/acid-core/src/eq.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (`pub mod eq;`)
- Test: `rust/crates/acid-core/tests/eq.rs` (create)

**Interfaces:**
- Produces: `Eq::new(sample_rate: f32) -> Eq`; `Eq::set(&mut self, on: bool, knobs: [f32; 3])` (knob positions, `0.5` = 0 dB); `Eq::process(&mut self, block: &mut [f32])`; `Eq::clear(&mut self)`; `pub fn gain_db(knob: f32) -> f32`; `pub const LOW_HZ: f32 = 120.0; MID_HZ: f32 = 1_000.0; HIGH_HZ: f32 = 6_000.0; MID_Q: f32 = 0.9; MAX_DB: f32 = 15.0;`

- [ ] **Step 1: Write the failing tests**

```rust
use acid_core::eq::{Eq, HIGH_HZ, LOW_HZ, MAX_DB, MID_HZ, gain_db};

const RATE: f32 = 48_000.0;

fn noise(n: usize) -> Vec<f32> {
    (0..n).map(|i| ((i as f32 * 12_989.123).sin() * 0.5)).collect()
}

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

/// A sine at `hz` through the EQ, measured after it has settled.
fn through(mut eq: Eq, knobs: [f32; 3], hz: f32) -> f32 {
    eq.set(true, knobs);
    let mut block: Vec<f32> = (0..4_800)
        .map(|i| (std::f32::consts::TAU * hz * i as f32 / RATE).sin() * 0.5)
        .collect();
    eq.process(&mut block[..2_400]);
    eq.process(&mut block[2_400..]);
    rms(&block[2_400..])
}

#[test]
fn three_bands_at_the_centre_are_bit_identical() {
    let input = noise(2_048);
    let mut eq = Eq::new(RATE);
    eq.set(true, [0.5, 0.5, 0.5]);
    let mut out = input.clone();
    eq.process(&mut out);
    assert_eq!(out, input, "a flat EQ must be the wire it sits in");
}

#[test]
fn each_band_moves_its_own_frequency_and_leaves_the_others() {
    let flat = [0.5, 0.5, 0.5];
    let mut low = flat;
    low[0] = 1.0;
    assert!(
        through(Eq::new(RATE), low, LOW_HZ) > through(Eq::new(RATE), flat, LOW_HZ) * 2.0,
        "+15 dB is about 5.6x at the shelf's own corner"
    );
    assert!(through(Eq::new(RATE), low, HIGH_HZ).abs() / through(Eq::new(RATE), flat, HIGH_HZ) < 1.1);

    let mut mid = flat;
    mid[1] = 1.0;
    assert!(through(Eq::new(RATE), mid, MID_HZ) > through(Eq::new(RATE), flat, MID_HZ) * 2.0);
    assert!(through(Eq::new(RATE), mid, LOW_HZ).abs() / through(Eq::new(RATE), flat, LOW_HZ) < 1.1);

    let mut high = flat;
    high[2] = 1.0;
    assert!(through(Eq::new(RATE), high, HIGH_HZ) > through(Eq::new(RATE), flat, HIGH_HZ) * 2.0);
}

#[test]
fn a_band_turned_off_is_the_wire_again() {
    let input = noise(1_024);
    let mut eq = Eq::new(RATE);
    eq.set(true, [1.0, 1.0, 1.0]);
    let mut warm = input.clone();
    eq.process(&mut warm);
    eq.set(false, [0.5, 0.5, 0.5]);
    let mut out = input.clone();
    eq.process(&mut out);
    assert_eq!(out, input, "ON off is bypass, not a very small EQ");
}

#[test]
fn a_full_sweep_never_steps_the_output() {
    // The knob moves from flat to +15 dB in one block: the coefficients may not jump, so the output may not either.
    let mut eq = Eq::new(RATE);
    eq.set(true, [0.5, 0.5, 0.5]);
    let mut previous = 0.0f32;
    let mut biggest = 0.0f32;
    for _ in 0..12 {
        let mut block: Vec<f32> = (0..512)
            .map(|i| (std::f32::consts::TAU * 1_000.0 * i as f32 / RATE).sin() * 0.5)
            .collect();
        eq.set(true, [1.0, 0.5, 0.5]);
        eq.process(&mut block);
        for sample in &block {
            biggest = biggest.max((sample - previous).abs());
            previous = *sample;
        }
    }
    // A sine of 0.5 at 1 kHz steps by at most 0.066 per sample at 48 kHz; a coefficient jump would show as far more.
    assert!(biggest < 0.1, "the sweep stepped the output by {biggest}");
}

#[test]
fn gain_db_is_zero_at_the_centre_and_fifteen_at_the_ends() {
    assert_eq!(gain_db(0.5), 0.0);
    assert!((gain_db(1.0) - MAX_DB).abs() < 1e-4);
    assert!((gain_db(0.0) + MAX_DB).abs() < 1e-4);
}
```

- [ ] **Step 2: Run them to fail**

Run: `cd rust && cargo test -p acid-core --test eq`
Expected: FAIL — `unresolved import acid_core::eq`.

- [ ] **Step 3: Implement `eq.rs`**

Three bands, each an RBJ cookbook biquad (low shelf, peaking, high shelf) whose coefficients are recomputed **once per block** from a gain that slews at most `MAX_STEP_DB_PER_BLOCK = 1.5` dB per block; a band whose settled gain is exactly 0 dB is a bypass — the input is copied through untouched, so `three_bands_at_the_centre_are_bit_identical` is an `assert_eq!` and not a tolerance. `clear()` zeroes every state. An engaged band's input carries the alternating `±1e-20` the reverb uses, so a silent input cannot leave denormals behind.

- [ ] **Step 4: Run the tests and the gates**

Run: `cd rust && cargo test -p acid-core --test eq && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS, clippy and fmt clean.

- [ ] **Step 5: Commit**

```bash
git add rust/crates/acid-core/src/eq.rs rust/crates/acid-core/src/lib.rs rust/crates/acid-core/tests/eq.rs
git commit -m "feat(core): a three-band console EQ that is a wire at the centre"
```

---

### Task 2: The delay

**Files:**
- Create: `rust/crates/acid-core/src/delay.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (`pub mod delay;`)
- Test: `rust/crates/acid-core/tests/delay.rs` (create)

**Interfaces:**
- Produces: `Delay::new(sample_rate: f32, max_seconds: f32) -> Delay`; `Delay::set(&mut self, on: bool, seconds: f32, feedback: f32, tone: f32, ping_pong: bool)`; `Delay::process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32])`; `Delay::is_silent(&self) -> bool`; `Delay::clear(&mut self)`; `Delay::max_seconds(&self) -> f32`; `pub enum Division { Sixteenth, EighthTriplet, Eighth, EighthDotted, Quarter, QuarterDotted, Half }` with `Division::ALL: [Division; 7]`, `Division::label(self) -> &'static str`, `Division::seconds(self, bpm: f32) -> f32`, and `pub fn affordable(line_seconds: f32) -> &'static [Division]` (the divisions whose `seconds(MIN_BPM)` fit the line).

- [ ] **Step 1: Write the failing tests**

```rust
use acid_core::delay::{Delay, Division, affordable};

const RATE: f32 = 48_000.0;
const LINE: f32 = 3.2;

fn render(delay: &mut Delay, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    delay.process(input, &mut l, &mut r);
    (l, r)
}

fn first_echo(seconds: f32) -> usize {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, seconds, 0.5, 1.0, false);
    let mut input = vec![0.0f32; (RATE * 2.0) as usize];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    l.iter()
        .enumerate()
        .skip(1)
        .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap())
        .map(|(i, _)| i)
        .unwrap()
}

#[test]
fn divisions_are_fractions_of_the_beat() {
    assert!((Division::Eighth.seconds(120.0) - 0.25).abs() < 1e-6);
    assert!((Division::QuarterDotted.seconds(120.0) - 0.75).abs() < 1e-6);
    assert!((Division::EighthTriplet.seconds(120.0) - 0.5 / 3.0).abs() < 1e-6);
    assert_eq!(Division::ALL.len(), 7);
    assert_eq!(Division::Eighth.label(), "1/8");
}

#[test]
fn an_echo_comes_back_at_its_time() {
    assert!((first_echo(0.25) as f32 / RATE - 0.25).abs() < 0.01);
    assert!((first_echo(0.75) as f32 / RATE - 0.75).abs() < 0.02);
}

#[test]
fn feedback_decays_and_the_line_goes_silent() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.05, 0.6, 1.0, false);
    let mut input = vec![0.0f32; 24_000];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    // Each repeat is quieter than the one before it.
    let peaks: Vec<f32> = (1..6)
        .map(|k| {
            let from = (RATE * 0.05 * k as f32) as usize;
            let to = from + (RATE * 0.02) as usize;
            l[from..to].iter().fold(0.0f32, |m, s| m.max(s.abs()))
        })
        .collect();
    assert!(peaks.windows(2).all(|pair| pair[1] < pair[0]), "{peaks:?}");
    // And once it has died, the instance says so.
    for _ in 0..40 {
        let _ = render(&mut delay, &vec![0.0; 4_800]);
    }
    assert!(delay.is_silent());
}

#[test]
fn ping_pong_alternates_the_sides() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.1, 0.8, 1.0, true);
    let mut input = vec![0.0f32; (RATE * 1.0) as usize];
    input[0] = 1.0;
    let (l, r) = render(&mut delay, &input);
    let at = (RATE * 0.1) as usize;
    let window = (RATE * 0.03) as usize;
    let left = l[at..at + window].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let right = r[at..at + window].iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(left > right * 4.0, "the first repeat is on one side: {left} {right}");
}

#[test]
fn a_darker_tone_takes_the_top_off_the_repeats() {
    let bright = {
        let mut delay = Delay::new(RATE, LINE);
        delay.set(true, 0.05, 0.8, 1.0, false);
        let mut input = vec![0.0f32; (RATE * 0.4) as usize];
        input[0] = 1.0;
        let (l, _) = render(&mut delay, &input);
        let from = (RATE * 0.15) as usize;
        l[from..from + (RATE * 0.05) as usize]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum::<f32>()
    };
    let dark = {
        let mut delay = Delay::new(RATE, LINE);
        delay.set(true, 0.05, 0.8, 0.0, false);
        let mut input = vec![0.0f32; (RATE * 0.4) as usize];
        input[0] = 1.0;
        let (l, _) = render(&mut delay, &input);
        let from = (RATE * 0.15) as usize;
        l[from..from + (RATE * 0.05) as usize]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum::<f32>()
    };
    assert!(dark < bright * 0.5, "TONE dark: {dark} bright: {bright}");
}

#[test]
fn a_time_change_bends_the_tail() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.25, 0.7, 1.0, false);
    let mut input = vec![0.0f32; (RATE * 1.0) as usize];
    input[0] = 1.0;
    let _ = render(&mut delay, &input);
    // Turn the time mid-tail: the output may move, but not jump.
    let mut biggest = 0.0f32;
    let mut previous = 0.0f32;
    for _ in 0..8 {
        delay.set(true, 0.1, 0.7, 1.0, false);
        let (l, _) = render(&mut delay, &vec![0.0; 1_024]);
        for sample in &l {
            biggest = biggest.max((sample - previous).abs());
            previous = *sample;
        }
    }
    assert!(biggest < 0.4, "a time turn stepped the output by {biggest}");
}

#[test]
fn on_off_fades_the_return_and_then_clears() {
    let mut delay = Delay::new(RATE, LINE);
    delay.set(true, 0.05, 0.9, 1.0, false);
    let mut input = vec![0.0f32; (RATE * 0.2) as usize];
    input[0] = 1.0;
    let (l, _) = render(&mut delay, &input);
    let tail = l.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(tail > 0.01, "the throw is already ringing");
    delay.set(false, 0.05, 0.9, 1.0, false);
    let (l, _) = render(&mut delay, &vec![0.0; (RATE * 0.1) as usize]);
    let after = l.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(after < tail * 0.1, "off faded the return: {after} of {tail}");
    for _ in 0..5 {
        let _ = render(&mut delay, &vec![0.0; 4_800]);
    }
    assert!(delay.is_silent(), "off clears the line once it has faded");
}

#[test]
fn eco_cannot_afford_the_half_note() {
    assert_eq!(affordable(3.2).len(), 7);
    let eco = affordable(2.0);
    assert_eq!(eco.len(), 6);
    assert!(!eco.contains(&Division::Half), "a 2 s line cannot hold 1/2 at 40 BPM");
}
```

- [ ] **Step 2: Run them to fail**

Run: `cd rust && cargo test -p acid-core --test delay`
Expected: FAIL — `unresolved import acid_core::delay`.

- [ ] **Step 3: Implement `delay.rs`**

Two lines sized `max_seconds` at `new`, read with linear interpolation from a length ramped by a `Smooth` (50 ms), a one-pole low-pass (400 Hz…16 kHz from `tone`) plus a fixed 120 Hz high-pass in the feedback loop, `feedback.clamp(0.0, 0.95)`, cross-feed when `ping_pong`, an input gain that keeps a unity send near unity, the `ON`-off fade reusing `REVERB_DYING_MS`, `is_silent()` with the reverb's `SILENCE`, and the division catalogue with `seconds(bpm)` from the configured tempo. `affordable` filters `Division::ALL` by `seconds(MIN_BPM) <= line_seconds`.

- [ ] **Step 4: Run the tests and the gates**

As Task 1, step 4, with `--test delay`.
Expected: PASS, clippy and fmt clean.

- [ ] **Step 5: Commit**

```bash
git add rust/crates/acid-core/src/delay.rs rust/crates/acid-core/src/lib.rs rust/crates/acid-core/tests/delay.rs
git commit -m "feat(core): a dub delay — divisions, a filtered loop, ping-pong"
```

---

### Task 3: The strip's EQ in the mixer, and the console's pin

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`eq_on`, `eq_low`, `eq_mid`, `eq_high`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Slot.eq`, the strip chain's top)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: `Eq` (Task 1).
- Produces: `SharedState::eq_on: AtomicBool`, `eq_low`/`eq_mid`/`eq_high: AtomicF32` (all `0.5` at launch); `Mixer::new(sample_rate, max_block, bus, eco: bool)` — the fourth argument arrives here as `false` at every call site and is used in Task 7. And one test helper beside `tests/mixer.rs`'s existing ones, which Tasks 4 and 5 also use:
  `fn peak_of(block: &[f32]) -> f32 { block.iter().fold(0.0f32, |m, s| m.max(s.abs())) }`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_strips_eq_shapes_its_dry_and_what_it_sends() {
    // LOW at +15 dB must raise a 120 Hz line's dry level *and* its send into its reverb.
    let rack = rack_of(1);
    let device = rack.device();
    device.state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, -2); 16])));
    device.state.eq_on.store(true, Ordering::Relaxed);
    device.state.eq_low.set(1.0);
    device.state.verb_send.set(1.0);
    device.state.reverb_on.store(true, Ordering::Relaxed);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    let with = peak_of(&l);
    // And the same rack with the band flat is quieter at the low end.
    let flat = rack_of(1);
    flat.device().state.set_pattern(Arc::new(Pattern::from_steps([Step::note(Pitch::A, -2); 16])));
    flat.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, flat.bus(), false);
    mixer.render(&mut l, &mut r);
    let without = peak_of(&l);
    assert!(with > without * 1.5, "the shelf moved the strip: {with} vs {without}");
}

#[test]
fn a_default_console_is_the_instrument_it_was() {
    // The reference chain the console replaced: machine, fader, pan, sum, limiter — nothing else.
    let rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);

    let mut reference = AudioRenderer::new(RATE, 1, Arc::clone(&rack.devices()[0].state), MAX_BLOCK);
    let mut mono = vec![0.0f32; MAX_BLOCK];
    reference.render_mono(&mut mono);
    let gain = master_volume(rack.devices()[0].state.volume.get());
    let mut limiter = Limiter::new(RATE);
    for (sample, channel) in mono.iter().zip(l.iter_mut()) {
        *channel = limiter.process(*sample * gain);
    }
    assert_eq!(l, mono, "a flat console must write the machine's own samples");
}
```

- [ ] **Step 2: Run them to fail**

Run: `cd rust && cargo test -p acid-app --test mixer a_strips_eq`
Expected: FAIL — `no field eq_on`.

- [ ] **Step 3: Implement**

`SharedState::new` gains the four cells (`eq_*` knob defaults `0.5`, `eq_on` false). `Slot` gains `eq: Eq`, built in `reconcile` behind the existing allocation, and `render_slot` applies it to the machine's frame **before** the pre tap: the EQ is the first thing the strip does. `Mixer::new` takes the `eco` flag (unused until Task 7) and every call site in the tree passes `false`.

- [ ] **Step 4: Run the tests and the gates**

Run: `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS; `no_alloc` still green; the other mixer tests unchanged.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(mixer): a strip's EQ, before its fader and its sends"
```

---

### Task 4: The strip's delay send

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`delay_send`, `delay_on`, `delay_time`, `delay_free`, `delay_feedback`, `delay_tone`, `delay_pingpong`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Slot.delay`, `Slot.delay_send: Smooth`, `Mixer::delays` pool, `render_slot`)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: `Delay`, `Division` (Task 2), `Eq` (Task 3).
- Produces: the strip's delay atomics as the spec's table names them; `Slot.delay: Option<Delay>` drawn from a pool of `MAX_DEVICES` spares that `Mixer::new` builds and `reconcile`/`bury` move in and out of; `Mixer::delay_pool_len() -> usize` (nine: the slots, the global, the parked).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_delay_send_dies_with_the_mute() {
    // Post-fader, post-mute: a muted strip feeds no echoes, and the tail already in the line keeps ringing.
    let rack = rack_of(1);
    let device = rack.device();
    device.state.delay_on.store(true, Ordering::Relaxed);
    device.state.delay_send.set(1.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    device.state.set_mute(true);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    let after_mute = peak_of(&l);
    device.state.set_transport(Transport::Stopped);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert!(peak_of(&l) < after_mute * 0.01, "a muted strip fed no echoes");
}

#[test]
fn the_delay_pool_is_sized_once() {
    let rack = rack_of(1);
    let mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    assert_eq!(mixer.delay_pool_len(), MAX_DEVICES + 1 + MAX_DEVICES);
}
```

- [ ] **Step 2: Run to fail** — `no field delay_on`.

- [ ] **Step 3: Implement**

`Mixer::new` builds `3.2 s` lines: one per slot, one global, and `MAX_DEVICES` parked; `reconcile` moves a spare into a new slot (a move, not an allocation) and `bury` moves it back beside the reverb it orphans. `render_slot` taps the delay send **from the dry tap** (post-fader, post-mute) into a per-slot send buffer, feeds the slot's line, and adds its wet to `left`/`right` — after the reverb's, and before the global sends are summed. The strip's delay parameters come from the strip's atomics, its time in seconds from `Division::seconds(tempo)` or the free knob.

- [ ] **Step 4: Gates, as Task 3. Expected PASS.**

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "feat(mixer): a strip's own delay, fed post-fader and post-mute"
```

---

### Task 5: The global EQ and the global delay

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs` (`GlobalMix` grows the two sets)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (the master chain)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: Tasks 1–4.
- Produces: `GlobalMix::eq_on/eq_low/eq_mid/eq_high` and `GlobalMix::delay_on/delay_time/delay_free/delay_feedback/delay_tone/delay_pingpong`; `Mixer`'s `eq_l: Eq`, `eq_r: Eq`, `global_delay: Delay`, `global_delay_send` buffer.

- [ ] **Step 1: Write the failing tests**

```rust
/// The tail a rack leaves behind: eight blocks playing, then one block stopped, and its peak.
fn tail_of(rack: &Rack) -> f32 {
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    rack.set_transport(Transport::Stopped);
    mixer.render(&mut l, &mut r);
    mixer.render(&mut l, &mut r);
    peak_of(&l)
}

#[test]
fn the_global_eq_sits_after_the_returns() {
    // A reverb tail is a return, so the master's shelf must move it; a per-strip EQ could not.
    let shelved = rack_of(1);
    shelved.device().state.verb_send.set(1.0);
    shelved.device().state.reverb_on.store(true, Ordering::Relaxed);
    shelved.device().state.reverb_size.set(0.95);
    shelved.global_arc().eq_on.store(true, Ordering::Relaxed);
    shelved.global_arc().eq_high.set(1.0);

    let mut flat = rack_of(1);
    flat.device().state.verb_send.set(1.0);
    flat.device().state.reverb_on.store(true, Ordering::Relaxed);
    flat.device().state.reverb_size.set(0.95);

    assert!(
        tail_of(&shelved) > tail_of(&flat) * 1.2,
        "the master's shelf must reach the returns"
    );
}

#[test]
fn a_global_send_puts_every_strip_into_one_shared_delay() {
    let two = rack_of(2);
    two.global_arc().delay_on.store(true, Ordering::Relaxed);
    two.global_arc().delay_time.set(0.2);
    two.global_arc().delay_feedback.set(0.6);
    for device in two.devices() {
        device.state.global_delay_send.set(1.0);
    }
    let one = rack_of(1);
    one.global_arc().delay_on.store(true, Ordering::Relaxed);
    one.global_arc().delay_time.set(0.2);
    one.global_arc().delay_feedback.set(0.6);
    one.device().state.global_delay_send.set(1.0);

    assert!(
        tail_of(&two) > tail_of(&one) * 1.4,
        "two strips feed one line, so the echo is the sum"
    );
}

#[test]
fn a_removed_devices_delay_fades_in_fifty_ms_without_a_click() {
    // The shape of phase 10's reverb test: two devices, the first faded to nothing so its dry cannot be the boundary,
    // the second throwing echoes; remove the throwing one and measure the boundary against the steps the tail was making.
    let rack = rack_of(2);
    rack.devices()[0].state.volume.set(0.0);
    let ringing = Arc::clone(&rack.devices()[1].state);
    ringing.delay_on.store(true, Ordering::Relaxed);
    ringing.delay_send.set(1.0);
    ringing.delay_time.set(0.5);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus(), false);
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..8 {
        mixer.render(&mut l, &mut r);
    }
    let before = peak_of(&l);
    rack.remove(1).expect("the rack keeps one device");
    mixer.render(&mut l, &mut r);
    let during = peak_of(&l);
    assert!(during <= before * 1.5, "the removal did not jump the tail");
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert_eq!(peak_of(&l), 0.0, "and past the fade there is nothing");
}
```

- [ ] **Step 2–5** — fail, implement, gates, commit `feat(mixer): the master's EQ and one delay for the whole rack`.

---

### Task 6: The band's three columns, and the strip's four sends

**Files:**
- Modify: `rust/crates/acid-app/src/ui/layout.rs` (`column_rects`, three columns)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (`Effect`, `BandRects` per column, `StripRects` four sends, the delay's `FREE`/`PING` keys, the EQ's three knobs)
- Test: `rust/crates/acid-app/tests/mixer_live.rs`

**Interfaces:**
- Produces: `pub enum Effect { Verb, Delay, Eq }` with `Effect::ALL: [Effect; 3]`, `Effect::title(self) -> &'static str`; `pub struct ColumnRects { pub heading: Rect, pub knobs: [Rect; 3], pub on: Rect, pub extras: [Rect; 2] }`; `pub struct BandRects { pub columns: [[ColumnRects; 2]; 3] }` (`[effect][row]`, row 0 the track's); `StripRects` renames its sends to `verb`, `verb_global`, `delay`, `delay_global` — and every caller moves with them: `draw_strip`, `draw_verb_row`, and the eight live tests that read `strip.verb`/`strip.global` or `band.track_*`, renamed to `band.columns[0][0].knobs[0]` and its siblings.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_band_has_three_columns_of_two_rows_each() {
    let band = ui::mixer_panel::band_rects(upper_band());
    assert_eq!(ui::mixer_panel::Effect::ALL.len(), 3);
    for (index, column) in band.columns.iter().enumerate() {
        for row in column {
            assert!(upper_band().contains_rect(row.on), "column {index} escapes the band");
            assert!(row.knobs.iter().all(|knob| upper_band().contains_rect(*knob)));
        }
    }
    // Left to right: REVERB, DELAY, EQ.
    assert!(band.columns[0][0].heading.left() < band.columns[1][0].heading.left());
    assert!(band.columns[1][0].heading.left() < band.columns[2][0].heading.left());
}

#[test]
fn a_strip_has_four_sends_in_one_row() {
    let strip = ui::mixer_panel::strip_rects(strips_area(), 1)[0];
    let sends = [strip.verb, strip.verb_global, strip.delay, strip.delay_global];
    assert!(sends.windows(2).all(|pair| pair[1].left() >= pair[0].right() - 0.01));
    assert!(sends.iter().all(|send| strip.strip.contains_rect(*send)));
    // The knob is as tall as it was: the row kept its height.
    assert!((sends[0].height() - 34.0).abs() < 0.5);
}
```

- [ ] **Step 2–5** — fail, implement the geometry, gates (`./docs/guide/check.sh` still ok), commit `feat(panel): three columns in the band, four sends on the strip`.

---

### Task 7: Eco

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Mixer::new(.., eco)` sizes 2 s lines)
- Modify: `rust/crates/acid-app/src/ui/settings.rs` (the `ECO ON`/`ECO OFF` row) and `main.rs` (read it at launch, reopen the stream on toggle)
- Modify: `rust/crates/acid-app/src/persist.rs` (`SavedState.eco`)
- Test: `rust/crates/acid-app/tests/settings_live.rs`, `tests/persist.rs`

**Interfaces:**
- Consumes: Task 6's `Effect`/`ColumnRects` (the panel's division list comes from `affordable`).
- Produces: `Mixer::delay_seconds() -> f32` (the line's length, `3.2` or `2.0` — not `delay_pool_len`, which counts instances); `PanelState::eco: bool`; the settings card's key.

- [ ] **Step 1: Write the failing tests** — an eco mixer's `delay_seconds()` reports `2.0` and a full one `3.2`, the `TIME` knob in synced mode offers six detents in eco and seven otherwise, the settings key flips the flag and is saved, and a v15 file opens with it off.

- [ ] **Step 2–5** — fail, implement, gates, commit `feat(eco): a settings switch for a smaller delay memory`.

---

### Task 8: The panel's wiring, and every control's words

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (the keys and knobs write the new atomics; `FREE`/`PING`; the EQ's three knobs and `ON`)
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (an entry per new control)
- Modify: `rust/crates/acid-app/src/ui/help.rs` (the card's new lines)
- Test: `rust/crates/acid-app/tests/mixer_live.rs`, `tips.rs`'s own tests

**Interfaces:**
- Consumes: Task 6's rects, Task 3–5's atomics.
- Produces: the face's behaviour; `Control::MixTrackEq`, `MixGlobalEq`, `MixTrackDelay`, `MixGlobalDelay`, `MixDelayFree`, `MixDelayPing`, `MixSendDelay`, `MixSendDelayGlobal`.

- [ ] **Step 1: Write the failing tests** — every new key flips its own atomic; the strip's four send knobs write four different atomics; `TIME` steps a division per detent when synced (like `drag_knob` on the waveform) and moves continuously when `FREE`; every new control has a tip and none share a title.

- [ ] **Step 2–5** — fail, implement, gates including `./docs/guide/check.sh`, commit `feat(panel): the EQ and delay on the face, and the words for them`.

---

### Task 9: The save file

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs` (`SAVE_VERSION = 16`, `Mix`, `GlobalMix`, `sanitize`, `mix_from`/`apply_mix`, `global_mix_from`/`apply_global`)
- Modify: `rust/crates/acid-app/src/device.rs` (`Rack::from_saved` writes the new cells)
- Test: `rust/crates/acid-app/tests/persist.rs`, `tests/restore.rs`

**Interfaces:**
- Consumes: every new atomic.
- Produces: `persist::Mix` with `eq_on, eq_low, eq_mid, eq_high, delay_send, global_delay_send, delay_on, delay_time, delay_free, delay_feedback, delay_tone, delay_pingpong`; `persist::GlobalMix` with `eq_on/low/mid/high`, `delay_on/time/free/feedback/tone/pingpong`; `SavedState.eco`.

- [ ] **Step 1: Write the failing tests** — a v15 file (this build's bytes with the new fields removed and the version rewritten) loads with every band flat, both delays off and the sends at zero; a v16 mix round-trips field for field; a wild mix is clamped (gains ±1, feedback 0.95, free time 10…1000, NaN → default); `eco` round-trips and defaults off; the pinned version test moves to sixteen.

- [ ] **Step 2–5** — fail, implement, gates, commit `feat(persist): the EQ, the delay and eco travel with the song, at SAVE_VERSION 16`.

---

### Task 10: The book, the ear, and the wishlist

**Files:**
- Create: `docs/guide/src/25-the-effects.md`
- Modify: `docs/guide/src/SUMMARY.md`, `24-the-mixer.md` (the band section), `20-reference.md` (the gesture table, the control table, the words), `13-settings.md` (the `ECO` row), `img/README.md`, `check.sh`, `EAR_TESTING.md`, `plans/future/wishlist.md`
- Create: `docs/guide/src/img/mixer.png` (retaken: the band changed) and a crop of the delay column

**Interfaces:** none in code.

- [ ] **Step 1: Write the page** — the three columns, the EQ's three bands and what each is for, the delay's `TIME`/`FDBK`/`TONE`/`FREE`/`PING`/`ON`, where each sits in the chain (EQ in, sends post-fader, master EQ after the returns), what `ON` off does to a delay (fades over a moment) and to a reverb (stops), and the eco switch's cost.
- [ ] **Step 2: Retake the pictures** the way `AGENTS.md` says (fresh `TAKKA_ACID_DATA_DIR`, an `Xvfb` whose `getdisplaygeometry` says `2000 1400` or more, `getwindowgeometry` `1960x1340`, pointer parked).
- [ ] **Step 3: Pin the facts** — `check.sh` gains `ECO`, `TRACK DELAY`, `TRACK EQ`, `1/8T`, and the sentence about what a muted strip's echoes do.
- [ ] **Step 4: The ear check** — a default console that sounds unchanged; the three bands by ear; the delay from a single repeat to a five-or-six-repeat throw; eco's lost half-note.
- [ ] **Step 5: The wishlist** — **choosing effects per track** (two per track, two global) with what would move; **a delay that can run away** with the soft-clip and the stability test.
- [ ] **Step 6: Gates and commit** — `cargo test --workspace`, clippy, fmt, `./docs/guide/check.sh`; `docs(guide): the effects — an EQ, a dub delay, and eco`.

---

## Progress

- **All ten tasks are done, on `phase-11-effects`, and the gates are green**: `cargo test --workspace` (88 test binaries),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and `./docs/guide/check.sh`. Nine commits, one
  per task, then the book's.
- **The design is the authority and the arithmetic in it was wrong once** (T2a below): eco offers **five** synced divisions, not
  six, because `1/4.` is 2.25 s at 40 BPM and a 2 s line cannot hold it. `01-the-effects.md` still says six; this is the
  correction, and the book says five.

### Tasks

- **Task 1 — the EQ.** `acid-core/src/eq.rs`, `tests/eq.rs`, five tests. Three RBJ bands (120 Hz shelf, 1 kHz bell at `Q = 0.9`,
  6 kHz shelf), ±15 dB with the centre exactly 0 dB, a band at 0 dB a **bypass** (`assert_eq!` over noise, not a tolerance), the
  gain slewing at `MAX_STEP_DB_PER_BLOCK = 1.5` per 512-sample window with the window counted across calls, the denormal offset
  the reverb uses, `clear()`.
  **Mutation-checked:** `bypassed()` forced to `false` fails `three_bands_at_the_centre_are_bit_identical`.
- **Task 2 — the delay.** `acid-core/src/delay.rs`, `tests/delay.rs`, nine tests. Two lines, a read from a ramped length with
  linear interpolation, a one-pole low-pass (400 Hz…16 kHz from `TONE`) plus a fixed 120 Hz high-pass in the loop, `FDBK` capped
  at `0.95`, ping-pong cross-feed, the `ON`-off fade over `param::DYING_MS` then `clear()`, `is_silent` on the reverb's `SILENCE`,
  and the division catalogue with `affordable`.
  **Mutation-checked:** the feedback clamp removed fails `the_feedback_cap_holds_however_the_knob_is_asked`; a snapping read
  pointer fails `a_time_change_bends_the_tail` (0.303 against a 0.044 bound).
- **Task 3 — the strip's EQ, and the console's pin.** `SharedState::eq_*`, `Slot.eq` applied after the machine and before the pre
  tap, `Mixer::new(.., eco)`. `a_default_console_is_the_instrument_it_was` is green as an `assert_eq!` against the hand-rolled
  reference chain.
- **Task 4 — the strip's delay.** The atomics, the pooled line, the post-fader/post-mute send, the return after the reverb's, the
  orphan carrying the line beside the room. `no_alloc` runs with the EQ engaged and the strip delays fed.
- **Task 5 — the rack's EQ and delay.** Four + six cells on `GlobalMix`, `SharedState::global_delay_send`, and the master chain
  now strips → every return → the rack's EQ → the master fader → the linked limiter. `render_global_delay` and `render_master_eq`
  are extracted so `render` still reads as the chain it is. `delay_pool_len` is nine.
- **Task 6 — the band's three columns and the strip's four sends.** `Effect` (`REVERB | DELAY | EQ`, one catalogue) drives the
  geometry, the headings and the tips; `ColumnRects` carries the heading, three knobs, `on` and two spare keys; `StripRects` has
  its four send cells at the height the row had. The two new sends are wired here (T6a) and the two new columns' *controls* arrived
  with their atomics in Task 8 (T6b). The strip's `egui::Id`s are unchanged (T6c).
- **Task 7 — eco.** `PanelState::eco`, the card's third switch, `SavedState.eco`, `Rig::reopen()` (with `request_device` delegating
  to it), `Mixer::delay_seconds()`. The flag the mixer factory reads is an `Arc<AtomicBool>`, set at the one place every eco
  change goes through (`Main::set_eco`), so the panel and the machine cannot disagree.
- **Task 8 — the panel's wiring and the words.** The delay column (`TIME`, `FDBK`, `TONE`, `FREE`/`SYNC`, `PING`, `ON`) and the EQ
  column (`LOW`, `MID`, `HIGH`, `ON`) both rows; `DelayParams`/`EqParams` with **one macro emitting both carriers**; `Row::tip`
  written out over the whole cross product; six new tip entries. `KnobSource::snap` is new: a switch lands on its detent when the
  hand lets go, never mid-drag (T8a). The help card's two mixer lines were rewritten, not added to (T8b).
- **Task 9 — the save file, at 16.** `Mix` and `GlobalMix` grew the effects' fields, `#[serde(default)]` throughout, one
  `sanitize_effects` body for both carriers, `global_delay_send` appended last (T9b), and the version pin moved to sixteen. The
  design's **second pin**, `the_console_still_writes_these_bytes`, landed here rather than in Task 3 (T9c): four blocks of the
  default console committed as `tests/fixtures/console_default.bin`, with an `#[ignore]`d regenerator.
- **Task 10 — the book, the ear and the wishlist.** `docs/guide/src/25-the-effects.md` is the page; `SUMMARY.md` lists it;
  `24-the-mixer.md`, `20-reference.md`, `13-settings.md` and `check.sh` follow it; fourteen ear checks in `EAR_TESTING.md`; the
  wishlist gained **choosing effects per track** and **a delay that can run away**. `mixer.png` was **retaken** (the band changed)
  and `delay-column.png` is new, both through `img/README.md`.

### Rulings, with what they cost if wrong

- **T1a — the plan's `through` measures 50 ms into a 100 ms slew.** It settles for twelve windows first. Cost: the test asserts
  the settled response, not the transient (which `a_full_sweep_never_steps_the_output` covers).
- **T1b — the slew is counted in samples across calls**, not per call, so a knob move is the same speed at any buffer size.
- **T1c — "through a `Smooth`" is a linear-in-dB rate limit with an exact arrival.** A one-pole only approaches zero and the design
  also requires a band bypassed only at *exactly* 0 dB. Cost: the curve is linear in dB, and `param::Smooth` is not used.
- **T1d — the plan's sweep test regenerated its sine every block**, so it measured the phase restart. One continuous sine now.
- **T2a — eco affords five divisions, not six.** `1/4.` at 40 BPM is 2.25 s. Cost: five detents where the design and the plan said
  six, and the book says five.
- **T2b — the ON-off test is measured at the fade**, not over the whole 100 ms a 50 ms fade cannot fill.
- **T2c — `a_time_change_bends_the_tail` could not fail**; it now fills the line with a tone and bounds the change by the tail's own
  steps. Cost: a different measurement from the plan's, of the same claim.
- **T2d — `param::DYING_MS` is the one fade length**, and the mixer's `REVERB_DYING_MS` aliases it.
- **T2e — the length snaps while the delay is off and ramps while it is on**, so a time set on a stopped delay is its time.
- **T3a — the plan's reference comparison wrote the reference into `l` and compared `l` with itself.** Cost: none; the claim is the
  same and the test can now fail.
- **T3b — the plan's test note `(A, -2)` is MIDI −3**, which the instrument plays as a rest; the test uses `(A, 1)`, 55 Hz.
- **T3c — a pair of silent measurements passes any ratio test.** Both halves now assert a floor first. Cost: none.
- **T4a — `delay_pool_len` counts the lines `new` lays out**: eight at Task 4, nine from Task 5 when the rack's line arrives.
- **T4b — `eco` is spent in `Mixer::new`** where the lines are made, not deferred to Task 7.
- **T4c — the mute test was green for nothing** ("no echoes after the mute" is true of a delay with no echoes); it now measures the
  send open against the send shut. Cost: none.
- **T5a — the global-EQ test measured a *strip* return**, which the master's EQ reaches from anywhere after the strips. It now
  measures the rack's own reverb return, and the mutation that moves the EQ in front of it fails at 114.44 against 118.23.
- **T5b — the removal test grew the half that bites**: the fading block must still carry the echoes, or a removal that dropped the
  line would pass.
- **T6a/T6b/T6c — as Task 6 above.** Costs: one commit where two columns are named but not yet drawn, and the extra control set in
  the next commit of the same branch.
- **T7a — the eco detent count is pinned from the engine here** and from the panel with the knob in Task 8.
- **T7b — the switch marks the session dirty**; `AUTOSAVE` or the next `SAVE` writes it. Cost: a player who flips eco and quits
  without saving loses the switch, exactly as with the autosave switch.
- **T8a — the per-frame snap did not work and the test caught it**: every frame pulled the position back onto the detent it started
  from, so with 4-px pointer moves the knob could not cross a midpoint. `knob_cell` now snaps on `drag_stopped`, which is
  `row_knobs`' own rule for the waveform knob — the second time this repo has paid for it. Cost: a stepped knob's stored value is
  continuous during the drag, and the mixer rounds it anyway.
- **T8b — the help card keeps three mixer lines**, so the two that described the console were rewritten rather than added to.
- **T9a — `delay_time` is clamped as a knob position, not a millisecond range.** The file stores the position; a free time is derived
  from it and clamped to the line. Cost: a file cannot express a free time outside 10 ms…1 s, because no position maps to one.
- **T9b — `global_delay_send` is appended last in `Mix`**, after every field a version-15 build knows.
- **T9c — the byte fixture landed with the save-file task** rather than Task 3, because that is the task about bytes.
- **T10a — the delay's mode key reads `SYNC` while synced and `FREE` when free**, and the book says both.

### The branch review, and what it changed

A `reviewer` subagent that wrote none of this read the whole branch against the design and this plan. It reported **no Critical**
findings, **eight Important** and nine Minor, and its verdict was BLOCK on the first six. What was done with them:

- **1 — a removed device's echoes coming back through the next device's line: refuted, and pinned.** `Delay::process` clears the
  line when the fade lands, so a line returned to the pool is already empty. The reviewer's reasoning was sound and its evidence
  was one missing step, so `a_reused_delay_line_does_not_play_the_removed_devices_throw` now states the invariant: a *muted* new
  device handed a used line must write exact silence.
- **2 — `## Progress` was never written: fixed**, by this section.
- **3 — `help-card.png` was stale: fixed**, retaken on the branch and its row rewritten; the card's settings line also gained `eco`,
  which it had been missing.
- **4 — `settings-card.png` was not retaken: fixed**, retaken with the third switch.
- **5 — eco desynced from the machine on a song or demo load: fixed.** One `Main::set_eco` now serves the switch, the song load and
  the demo load, so the panel's detents and the lines' length move together. Cost: a load that changes the switch reopens the
  stream, which is the same moment of silence the switch costs.
- **6 — the byte fixture's provenance was unearned: verified.** Phase 10's mixer was built in a throwaway worktree of `main`, the
  same four blocks dumped, and the two files are **byte for byte identical** (`sha256 15fcad06…3b858`). The test's comment now
  says how that was established. Cost of not having checked: the round's second pin would have been a drift guard wearing a
  regression test's clothes.
- **7 — the 0.65× claim had no test: fixed, and it found two real geometry bugs.** The band's second row ended exactly on the
  band's bottom edge and rounded outside it at 0.65×, and the three knob cells were one gap short, so the third knob's right edge
  sat over the `ON` key's left edge at *every* scale — a click in that strip went to the key. The row is 56 design px tall now and
  the cells subtract three gaps. `the_band_and_the_four_sends_still_work_at_the_smallest_window` asserts the rects are inside the
  band and that no two controls in a column overlap.
- **8 — three tests the design named were missing: added.** The four sends now drag four different atomics (`DLY` and `GDL` were
  drawn but untested); `the_rack_rows_of_the_delay_and_eq_columns_write_the_racks_atomics` covers both new columns' second row, so
  passing the track where the rack belongs fails; and `a_free_delay_time_runs_from_ten_milliseconds_to_one_second` pins
  `param::free_delay_seconds`, which had two callers and no test.
- **Minors, fixed because they were one line and in files the pass touched:** the page's "all four reverbs" (there are two), the
  page never naming `SYNC`, `eq.rs`'s "the only place that order is written" (it is the place the order is *defined*), the stale
  `no_alloc` comment and the rack's stores inside the per-device loop, and two copies of a master-fader sentence the round made
  incomplete (the tip and the mixer page now say "every return").
- **Minors deferred, with the reason:**
  - **The delay's silence gate** was `delay_on || !is_silent()` where the reverb's is `on && (feeding || !is_silent())`, so an `ON`
    delay with a shut send ran a full pass per sample forever. **Fixed** (it was two lines), but **with no test**: the skip is a
    cost rather than a sound, and the reverb's identical gate has never had one either. Cost if wrong: a delay that should be
    skipped is not, which is CPU and not the mix.
  - **The mid-fade `ON` jump** (pressing `ON` again inside the off-fade snapped the return to full) is **fixed** by a symmetric
    ramp — the gain now walks towards its target both ways — and that fix has **no test**: three attempts were each defeated by
    the tail's own shape (a burst's discontinuity is bigger than the gain jump) and by the gain being private. Cost if wrong: a
    click on a double-click of a key, which is what the fix removes.
  - **The v15 test's list of field names** is hand-kept (`const EFFECT_FIELDS`). It cannot be generated: the repo has no version-15
    schema to subtract from. Cost if wrong: a thirteenth field added later is not removed from the JSON and the leg stops proving
    that an absent field defaults; the test's own comment says the list must grow with the struct.
  - **`free_delay_seconds`, the `TIME` mapping and the truth of "no detent lies"** are pinned from both ends (engine and panel)
    rather than by one test of the round trip.

### What is not verified

- **The 0.65× *click* path.** The geometry is asserted at 0.65×; the drag is driven at the design size, because `drag_knob` runs
  its frames at the size its rects were measured at (phase 10's T8f) and a 0.65× drag would need a second harness. The rects being
  inside the band and not overlapping is the proxy, and the click path is driven at the design size by the tests above.
- **The two fixes with no test** (the delay's gate, the mid-fade ramp), as above.
- **`Main::set_eco`** is verified by construction — one function, three call sites — and not by a test: `TakkaApp` needs an audio
  device to build. The panel half (the detents following `state.eco`) is covered by the mixer's `eco_sizes_the_lines_and_nothing_else`
  and the knob test in `mixer_live.rs`.
- **The branch review at the pull request** is this section's subject; the PR itself is opened after it, for an approving review.
