# The Track Mixer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the rack a mixing console — four channel strips and a master on a `MIX` face, a per-track and a global reverb as sends, pan, meters, and a saved mix — without moving the sound of a song that has not touched it.

**Architecture:** The machines stay mono; the **mixer** becomes the stereo bus. Each strip is machine → pre-tap → fader (`VOLUME`'s gain, moved out of `Engine`) → mute → post-taps → dry × pan, with two sends into one Freeverb per strip and one globally, a linked limiter over the master sum, and peak meters published as atomics. The face is a seventh view over the same 406 px the knobs and step row use, reached by a `MIX` key and drawn from `PanelState` alone.

**Tech Stack:** Rust 2024, `acid-core` (engine, DSP, limiter, the new reverb), `acid-app` (egui 0.37 / eframe, cpal, midir, serde), `cargo test`/`clippy`/`fmt`.

**Spec:** `plans/phase 10/01-the-track-mixer.md` — read it first. Every value this plan pins (the pan formula, the fold-down, `REVERB_DYING_MS`, the 406 px face, the limiter's per-sample gain) comes from there; where the plan is silent, the spec's *What is left to the builder* is the implementer's.

## Global Constraints

- **The callback allocates nothing, locks nothing, scans nothing.** `tests/no_alloc.rs` stays green in every task. The only allocation on the audio path remains `Mixer::reconcile`'s `Vec` (and, on a device add, that device's reverb) — both named in the code.
- **The fader is `SharedState::volume`.** One atomic, one gain. No second level anywhere.
- **Pan law:** `pan_gains(p) = (if p > 0 { 1 - p } else { 1 }, if p < 0 { 1 + p } else { 1 })`, so centre is unity in both channels.
- **Limiter:** `max(|L|, |R|)` **per sample** into the existing envelope; one gain to both channels. Never per block.
- **Fold-down:** two or more channels get `L`, `R`, then silence; one channel gets `(L + R) * 0.5`.
- **`REVERB_DYING_MS = 50.0`**; the orphan pool is `MAX_DEVICES` slots allocated with the mixer.
- **The mixer area is 406 px** (y 114…520 of the 980 × 670 design), strips are 183 px wide, the master is at the wall.
- **Meters repaint at 16 ms while the mixer is up**, 200 ms otherwise — nowhere else.
- **`SAVE_VERSION` 15**; every new field `#[serde(default)]`; `sanitize` clamps; a v14 file loads at today's sound.
- **Catalogue rules** (AGENTS.md): `Switch::Mix` joins `Switch::ALL` and every match over it is written out; no `_` arms; no font glyphs; an `egui::Id` is behaviour and is named, never numbered.
- **Gate, every task:** `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`, plus `./docs/guide/check.sh` from the root when the book moves.

## Review Focus

The failure modes the spec implies and no single task's tests would otherwise catch. Each has its test named in the task that owns the code.

1. **A one-channel output device** — the fold-down must not double a centred mix and must not make a hard-panned strip vanish. Owned by Task 3.
2. **A device removed while its reverb is ringing** — no click, no ghost, no allocation. Owned by Task 6.
3. **A fader or send moved while the transport is stopped** — a 303 must snap (no fade-in on the next hit) and zero must be exact silence. Owned by Tasks 1 and 8.
4. **A v14 song opened by v15** — identical sound, mix at defaults; and a v15 mix survives a save/load round trip. Owned by Task 10.
5. **A one-device first run** — strips keep their width, the master sits at the wall, nothing empty-panics. Owned by Task 8.

---

### Task 1: The fader gain moves into the mixer

**Files:**
- Modify: `rust/crates/acid-core/src/engine.rs` (the render tail, and a new `is_quiet`)
- Modify: `rust/crates/acid-app/src/audio/renderer.rs` (`apply`, `apply_volume`, `Machine::Drums`, `is_quiet`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Slot`, `render_slot`)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: `acid_core::param::{master_volume, Smooth, VOLUME_MS}`, `SharedState::volume`, `Rack::bus()`, `Rack::set_transport`.
- Produces: `AudioRenderer::is_quiet(&self) -> bool` — `Engine`'s `!playing && !voice.is_active()`; `false` for `Drums`. The mixer's `Slot` keeps a `volume: Smooth` and applies `master_volume(state.volume.get())` before the mute ramp; a `true` from `is_quiet` snaps it.

- [ ] **Step 1: Write the failing test** — in `tests/mixer.rs`, beside the existing ceiling tests.

```rust
/// The peak of one block, on a one-device rack at `volume`, with the line playing.
fn peak_at(volume: f32) -> f32 {
    let rack = rack_of(1);
    rack.device().state.volume.set(volume);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let mut out = vec![0.0; MAX_BLOCK];
    mixer.render_mono(&mut out);
    out.iter().fold(0.0f32, |m, s| m.max(s.abs()))
}

#[test]
fn the_fader_is_applied_once_and_a_full_fader_is_unity() {
    // master_volume(0.5) is 0.25 (k²). Applied twice — engine and mixer — the ratio would be 0.0625.
    let ratio = peak_at(0.5) / peak_at(1.0);
    assert!(
        (ratio - 0.25).abs() < 0.02,
        "the fader must be one gain, not two: ratio {ratio}"
    );
}

#[test]
fn a_fader_moved_on_a_stopped_303_reaches_the_next_hit_at_once() {
    // The snap. With the line stopped, a fader move must arrive at the next hit whole, not faded in over
    // VOLUME_MS — so the first 64 samples after PLAY at fader 0.25 are 0.25 of the same samples at 1.0.
    let run = |volume: f32| {
        let rack = rack_of(1);
        rack.device().state.volume.set(1.0);
        rack.set_transport(Transport::Stopped);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
        let mut warm = vec![0.0; MAX_BLOCK];
        mixer.render_mono(&mut warm); // settle the smoother at unity with nothing sounding
        rack.device().state.volume.set(volume);
        rack.set_transport(Transport::Playing);
        let mut after = vec![0.0; MAX_BLOCK];
        mixer.render_mono(&mut after);
        after[..64].iter().fold(0.0f32, |m, s| m.max(s.abs()))
    };
    let ratio = run(0.25) / run(1.0);
    assert!(
        (ratio - 0.25).abs() < 0.02,
        "a ramp instead of a snap would start near unity: ratio {ratio}"
    );
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cd rust && cargo test --workspace the_fader_is_applied_once`
Expected: FAIL — the ratio is `0.0625`, because `Engine` and the renderer both scale.

- [ ] **Step 3: Implement**

`acid-core/src/engine.rs`: `render`'s per-sample tail becomes `self.limiter.process(self.drive.process(*sample))`; delete the `volume` field, `set_volume`, and `Engine::is_quiet`'s only caller. Add

```rust
/// Nothing would sound if this block were rendered now: the line is stopped and no voice is active. The
/// condition `set_volume` used to snap its smoother on, now asked by whoever owns the gain.
pub fn is_quiet(&self) -> bool { … }
```
(It is the current `set_volume` snap condition, moved verbatim.)

`acid-app/src/audio/renderer.rs`: delete `apply_volume` and `Machine::Drums { volume }`; `apply` drops `engine.set_volume(params.volume)`; add

```rust
/// Nothing is sounding on this machine (see `Engine::is_quiet`). A drum machine answers `false`: it has no
/// such predicate yet, so its gain keeps today's ramp-only behaviour.
pub fn is_quiet(&self) -> bool { … }
```

`acid-app/src/audio/mixer.rs`: `Slot` gains `volume: Smooth` (initial `master_volume(state.volume.get())`, `VOLUME_MS`, `sample_rate`); `render_slot` becomes

```rust
fn render_slot(slot: &mut Slot, frame: &mut [f32], chunk: &mut [f32]) {
    let target = if slot.state.is_muted() { 0.0 } else { 1.0 };
    slot.renderer.render_mono(frame);
    let gain = master_volume(slot.state.volume.get());
    for (sample, device) in chunk.iter_mut().zip(frame.iter()) {
        let fade = slot.mute.process(target);
        let level = if slot.renderer.is_quiet() { slot.volume.snap(gain) } else { slot.volume.process(gain) };
        *sample += device * level * fade;
    }
}
```
(Exact silence at volume 0 is preserved because `master_volume(0.0) == 0.0`.)

- [ ] **Step 4: Run the tests and the gates**

Run: `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
Expected: PASS, clippy and fmt clean. `tests/mixer.rs::one_device_through_the_mixer_is_the_device_it_was` still passes — at unity the two gains were one.

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "refactor(audio): the fader is the machine's volume, applied by the mixer"
```

---

### Task 2: The linked limiter

**Files:**
- Modify: `rust/crates/acid-core/src/limiter.rs`
- Test: `rust/crates/acid-core/tests/limiter.rs` (create)

**Interfaces:**
- Consumes: `Limiter`'s existing envelope, `CEILING`, `RELEASE_MS`.
- Produces: `pub fn process_pair(&mut self, left: f32, right: f32) -> (f32, f32)` — the envelope sees `max(|l|, |r|)`, one gain is applied to both, each output is clamped to `±ceiling`.

- [ ] **Step 1: Write the failing test**

```rust
use acid_core::limiter::{CEILING, Limiter};

#[test]
fn a_centred_pair_is_sample_identical_to_one_channel() {
    // L == R must cost nothing: every existing song is centred.
    let mut single = Limiter::new(48_000.0);
    let mut pair = Limiter::new(48_000.0);
    for i in 0..4_800 {
        let x = (i as f32 * 0.01).sin() * 0.4;
        let (l, r) = pair.process_pair(x, x);
        assert_eq!(l, single.process(x));
        assert_eq!(r, l);
    }
}

#[test]
fn one_gain_holds_the_louder_channel_and_ducks_the_other_equally() {
    let mut pair = Limiter::new(48_000.0);
    for _ in 0..100 {
        pair.process_pair(4.0, 0.5);
    }
    let mut loud_alone = Limiter::new(48_000.0);
    for _ in 0..100 {
        loud_alone.process(4.0);
    }
    let (l, r) = pair.process_pair(4.0, 0.5);
    assert!((l / loud_alone.process(4.0) - 1.0).abs() < 0.01, "the loud side holds the ceiling");
    assert!((r / 0.5 - l / 4.0).abs() < 1e-6, "the quiet side gets the same gain");
    assert!(l <= CEILING && r <= CEILING);
}
```

- [ ] **Step 2: Run to fail** — `cargo test --workspace --test limiter` → FAIL, `process_pair` not found.

- [ ] **Step 3: Implement** — `Limiter` keeps one `gain`/`env`; `process_pair` computes the envelope from `left.abs().max(right.abs())`, runs the same attack/release, and scales both. `process` becomes `process_pair(x, x).0` so there is one body and one envelope rule.

- [ ] **Step 4: Run the gates** — as Task 1, step 4.

- [ ] **Step 5: Commit** — `feat(audio): a linked limiter holds both channels with one gain`

---

### Task 3: The stereo bus, pan, and the fold-down

**Files:**
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`render_mono` → `render`, `pan_gains`, the L/R sums)
- Modify: `rust/crates/acid-app/src/audio/mod.rs` (`RenderFn`, `spawn`, `fold_frame`)
- Modify: `rust/crates/acid-app/src/state.rs` (`pan` atomic, `Parameters::pan`)
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (`PanelState` needs nothing yet)
- Test: `rust/crates/acid-app/tests/mixer.rs`, and a `#[cfg(test)] mod tests` in `audio/mod.rs` for `fold_frame`

**Interfaces:**
- Consumes: `Limiter::process_pair` (Task 2), `SharedState::volume` (Task 1).
- Produces: `pub fn pan_gains(pan: f32) -> (f32, f32)` (in `audio::mixer`); `pub fn render(&mut self, left: &mut [f32], right: &mut [f32])`; `pub type RenderFn = Box<dyn FnMut(&mut [f32], &mut [f32]) + Send>`; `pub fn fold_frame(channels: u16, left: f32, right: f32, frame: &mut [f32])`; `SharedState::pan: AtomicF32` (default 0.0); `Parameters::pan: f32`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_centred_strip_is_unity_in_both_channels() {
    let rack = rack_of(1);
    rack.device().state.pan.set(0.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(l.iter().any(|s| s.abs() > 0.01), "the strip must sound");
    assert_eq!(l, r, "centre is unity in both channels");
}

#[test]
fn a_hard_left_strip_is_silent_on_the_right() {
    let rack = rack_of(1);
    rack.device().state.pan.set(-1.0);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert!(l.iter().any(|s| s.abs() > 0.01));
    assert!(r.iter().all(|s| *s == 0.0), "a hard-left strip is silent on the right");
}
```

and, in `audio/mod.rs`:

```rust
#[test]
fn a_mono_device_hears_the_fold_down_and_never_double_the_mix() {
    // A centred strip: L == R == x. Mono must be x (not 2x), and stereo must be x on both sides.
    let mut one = [0.0f32; 1];
    fold_frame(1, 0.5, 0.5, &mut one);
    assert_eq!(one, [0.5]);
    let mut two = [0.0f32; 2];
    fold_frame(2, 0.5, 0.5, &mut two);
    assert_eq!(two, [0.5, 0.5]);
    // A hard-panned strip survives a mono device, at the 6 dB the fold-down costs.
    let mut left = [0.0f32; 1];
    fold_frame(1, 1.0, 0.0, &mut left);
    assert_eq!(left, [0.5]);
    // Channels past the second are silent, not copies.
    let mut six = [1.0f32; 6];
    fold_frame(6, 0.5, 0.25, &mut six);
    assert_eq!(six, [0.5, 0.25, 0.0, 0.0, 0.0, 0.0]);
}
```

- [ ] **Step 2: Run to fail** — `cargo test --workspace a_centred_strip` → FAIL, no `pan` field, no `render`.

- [ ] **Step 3: Implement**
  - `state.rs`: `pan: AtomicF32::new(0.0)`, included in `Parameters::read`.
  - `mixer.rs`: two sums per block (`left`, `right`), the pan applied to the strip's dry after the mute ramp, `Limiter::process_pair` over the sums. Delete `render_mono`.
  - `mod.rs`: `RenderFn` takes two frames; `spawn` calls it with `left`/`right` scratch and writes each frame with `fold_frame(channels, l, r, &mut out[i * channels..])`.
  - Every `render_mono` call site (the stream in `main`, `tests/mixer.rs`, `demo_render`) moves to `render`.


- [ ] **Step 4: Run the gates** — as Task 1.

- [ ] **Step 5: Commit** — `feat(audio): the bus is stereo, panned, and folds down to one channel`

---

### Task 4: Meters, and the global mix's home

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`peak: AtomicF32`)
- Modify: `rust/crates/acid-app/src/device.rs` (new `GlobalMix`, `BusState::global`, `Rack` owning it)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (publish per block)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: the stereo sums (Task 3).
- Produces: `SharedState::peak: AtomicF32` (post-mute, pre-pan peak of the last block); `pub struct GlobalMix { pub master: AtomicF32, pub master_peak: AtomicF32 }` (this task; the reverb fields arrive in Task 6); `BusState::global: Arc<GlobalMix>`; `Rack::global_arc(&self) -> Arc<GlobalMix>`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_strips_meter_reads_its_post_mute_peak() {
    let rack = rack_of(1);
    rack.set_transport(Transport::Playing);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    let peak = rack.devices()[0].state.peak.get();
    assert!(peak > 0.01, "a playing strip has a meter: {peak}");
    assert_eq!(peak, l.iter().fold(0.0f32, |m, s| m.max(s.abs())), "the meter is the dry peak");
}

#[test]
fn a_muted_strip_meters_zero_and_the_master_still_moves() {
    let rack = rack_of(2);
    rack.set_transport(Transport::Playing);
    rack.devices()[0].state.set_mute(true);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    assert_eq!(rack.devices()[0].state.peak.get(), 0.0);
    assert!(rack.devices()[1].state.peak.get() > 0.01);
    assert!(rack.global_arc().master_peak.get() > 0.01);
}
```

- [ ] **Step 2: Run to fail** — `cargo test --workspace a_strips_meter` → FAIL, no `peak`.

- [ ] **Step 3: Implement** — the mixer computes each strip's peak while summing (one `fold` over the block, `0.0` when muted) and stores it once; the master peak is `max(|L|,|R|)` **after** the limiter. `GlobalMix` is created by `Rack::new`/`Rack::from_saved` and cloned into `BusState` by `publish`.

- [ ] **Step 4: Run the gates** — as Task 1; `tests/no_alloc.rs` must stay green (four atomic stores a block are the point of the design).

- [ ] **Step 5: Commit** — `feat(audio): strips and the master publish peak meters`

---

### Task 5: The reverb

**Files:**
- Create: `rust/crates/acid-core/src/reverb.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (`pub mod reverb;`)
- Test: `rust/crates/acid-core/tests/reverb.rs`

**Interfaces:**
- Produces:

```rust
pub struct Reverb { /* 8 combs + 4 allpasses per channel, one pre-delay line */ }

impl Reverb {
    pub fn new(sample_rate: f32) -> Self;
    /// `size` and `damp` are 0…1 knobs, `predelay` is 0…1 mapped to 0…100 ms, `on` false clears the tail.
    pub fn set(&mut self, on: bool, size: f32, damp: f32, predelay: f32);
    /// Mono in, stereo out; `out_l`/`out_r` are overwritten (wet only).
    pub fn process(&mut self, input: &[f32], out_l: &mut [f32], out_r: &mut [f32]);
    /// The tail is below audibility and the next block would be exact silence: the mixer skips the call.
    pub fn is_silent(&self) -> bool;
    pub fn clear(&mut self);
}
```

- [ ] **Step 1: Write the failing tests**

```rust
use acid_core::reverb::Reverb;

const RATE: f32 = 48_000.0;

fn render(r: &mut Reverb, input: &[f32]) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut rgt) = (vec![0.0; input.len()], vec![0.0; input.len()]);
    r.process(input, &mut l, &mut rgt);
    (l, rgt)
}

#[test]
fn a_bypassed_reverb_is_exact_silence() {
    let mut r = Reverb::new(RATE);
    r.set(false, 0.9, 0.4, 0.0);
    let (l, rt) = render(&mut r, &vec![0.5; 512]);
    assert!(l.iter().all(|s| *s == 0.0) && rt.iter().all(|s| *s == 0.0));
}

#[test]
fn an_impulse_rings_a_stereo_tail_that_never_goes_non_finite() {
    let mut r = Reverb::new(RATE);
    r.set(true, 0.9, 0.3, 0.0);
    let mut input = vec![0.0; 48_000];
    input[0] = 1.0;
    let (l, rt) = render(&mut r, &input);
    assert!(l.iter().all(|s| s.is_finite()) && rt.iter().all(|s| s.is_finite()));
    assert!(l[100..].iter().any(|s| s.abs() > 1e-4), "the tail must last past the impulse");
    assert!(l != rt, "the two channels must decorrelate");
}

#[test]
fn a_bigger_size_rings_longer_and_switching_off_clears_it() {
    let mut short = Reverb::new(RATE);
    short.set(true, 0.1, 0.5, 0.0);
    let mut long = Reverb::new(RATE);
    long.set(true, 0.95, 0.5, 0.0);
    let mut input = vec![0.0; 24_000];
    input[0] = 1.0;
    let (s, _) = render(&mut short, &input);
    let (g, _) = render(&mut long, &input);
    let energy = |x: &[f32]| x[12_000..].iter().map(|s| s * s).sum::<f32>();
    assert!(energy(&g) > energy(&s) * 4.0, "SIZE must lengthen the tail");

    long.set(false, 0.95, 0.5, 0.0);
    let (after, _) = render(&mut long, &vec![0.0; 64]);
    assert!(after.iter().all(|s| *s == 0.0), "switching off clears the tail");
}

#[test]
fn a_decayed_tail_reports_silent() {
    let mut r = Reverb::new(RATE);
    r.set(true, 0.1, 0.9, 0.0);
    let mut input = vec![0.0; 4];
    input[0] = 1.0;
    render(&mut r, &input);
    for _ in 0..600 {
        render(&mut r, &vec![0.0; 480_00 / 10]);
    }
    assert!(r.is_silent(), "a dead tail must be skippable");
}
```

- [ ] **Step 2: Run to fail** — `cargo test --workspace --test reverb` → FAIL, no module.

- [ ] **Step 3: Implement** — the Freeverb topology the spec names: eight parallel combs (1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617 samples at 44.1 kHz, scaled by `sample_rate / 44_100`) into four series allpasses (556, 441, 341, 225), the right channel offset by 23 samples, a `SIZE`-driven feedback in `0.70…0.98`, `DAMP` as the one-pole coefficient in each comb's feedback path, a mono pre-delay of up to 100 ms ahead of the combs, and an alternating `±1e-20` offset in each feedback path. `is_silent` answers whether every comb's output has been below `1e-6` for the last block. No allocation outside `new`.

- [ ] **Step 4: Run the gates** — as Task 1.

- [ ] **Step 5: Commit** — `feat(core): a Freeverb-shaped reverb, mono in and stereo out`

---

### Task 6: The strip reverbs, the sends, and the dying tail

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`verb_send`, `verb_pre`, `reverb_on/size/damp/predelay`, `Parameters`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Slot::reverb`, the sends, `Orphan`, the fade)
- Modify: `rust/crates/acid-app/src/device.rs` (`GlobalMix` grows the global reverb's four)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: `Reverb` (Task 5), the stereo sums (Task 3), `SharedState::volume` (Task 1).
- Produces: `pub const REVERB_DYING_MS: f32 = 50.0;` in `audio/mixer.rs`. `Slot` gains `reverb: Reverb`, `verb: Smooth`; `Mixer` gains `orphans: Vec<Option<Orphan>>` sized `MAX_DEVICES` in `new`. `SharedState` gains the five atomics; `Parameters` gains `verb_send`, `verb_pre`, `reverb_on`, `reverb_size`, `reverb_damp`, `reverb_predelay`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_pre_fader_send_feeds_the_reverb_while_the_strip_is_muted() {
    let rack = rack_of(1);
    let state = rack.device().state.clone();
    state.set_transport(Transport::Playing);
    state.verb_pre.set(true, Ordering::Relaxed);
    state.verb_send.set(1.0, Ordering::Relaxed);
    state.reverb_on.set(true, Ordering::Relaxed);
    state.reverb_size.set(0.9, Ordering::Relaxed);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);            // let the tail build
    state.set_mute(true);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r);
    }
    assert!(l.iter().any(|s| s.abs() > 1e-4), "a PRE send keeps feeding a muted strip's reverb");
}

#[test]
fn a_post_fader_send_dies_with_the_mute() {
    // The same setup with `verb_pre = false`: mute the strip and let the tail decay, then the output is exact silence.
    let rack = rack_of(1);
    let state = rack.device().state.clone();
    state.set_transport(Transport::Playing);
    state.verb_pre.set(false, Ordering::Relaxed);
    state.verb_send.set(1.0, Ordering::Relaxed);
    state.reverb_on.set(true, Ordering::Relaxed);
    state.reverb_size.set(0.9, Ordering::Relaxed);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    mixer.render(&mut l, &mut r);
    state.set_mute(true);
    for _ in 0..100 {
        mixer.render(&mut l, &mut r);
    }
    assert!(l.iter().all(|s| *s == 0.0) && r.iter().all(|s| *s == 0.0), "a POST send dies with the mute");
}

#[test]
fn a_removed_devices_reverb_fades_in_fifty_ms_without_a_click() {
    // One strip, ringing. Stop it, remove it, and the fade is a ramp, not a chop: the biggest step across the
    // boundary is no bigger than the steps the same tail was already making.
    let rack = rack_of(1);
    rack.device().state.set_transport(Transport::Playing);
    rack.device().state.reverb_on.set(true, Ordering::Relaxed);
    rack.device().state.verb_send.set(1.0, Ordering::Relaxed);
    rack.device().state.reverb_size.set(0.9, Ordering::Relaxed);
    let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
    let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
    for _ in 0..40 {
        mixer.render(&mut l, &mut r); // build a tail
    }
    rack.device().state.set_transport(Transport::Stopped);
    mixer.render(&mut l, &mut r);
    let alive: f32 = l.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    rack.remove(0).expect("a device to remove"); // or `rack.remove_selected()` — the Rack's own verb
    rack.publish();
    let mut across = vec![0.0; MAX_BLOCK];
    mixer.render(&mut across, &mut r);
    let boundary: f32 = across.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    assert!(boundary <= alive * 1.5 + 1e-6, "the removal chopped the tail: {boundary} vs {alive}");

    // Past the fade there is nothing left to hear.
    for _ in 0..30 {
        mixer.render(&mut l, &mut r);
    }
    assert!(l.iter().all(|s| s.abs() < 1e-4), "the removed strip's reverb is gone after its fade");
}

#[test]
fn the_orphan_pool_is_sized_once() {
    let mixer = Mixer::new(RATE, MAX_BLOCK, rack_of(1).bus());
    assert_eq!(mixer.orphan_capacity(), MAX_DEVICES);
}
```

- [ ] **Step 2: Run to fail** — `cargo test --workspace a_pre_fader_send` → FAIL, no fields.

- [ ] **Step 3: Implement** — the strip's chain in `render_slot`: render the machine into `frame`; the pre tap is `frame`; the fader gain; the mute ramp; the post taps are the muted frame; the dry is `muted × pan_gains`; the send sums into the strip's reverb input; the reverb output is added to the master sums. `reconcile` moves a dropped slot's `Reverb` into `orphans` (`std::mem::take`), where a `dying: Smooth` ramps its return to zero over `REVERB_DYING_MS` before the slot is cleared. Every reverb whose `on` is false or `is_silent()` and whose send is 0 is skipped.

- [ ] **Step 4: Run the gates** — as Task 1; `tests/no_alloc.rs` must stay green (the reconcile exception grows by one `Reverb` on a device add, which the code must name in a comment).

- [ ] **Step 5: Commit** — `feat(audio): a reverb per strip, sent pre or post, fading when its device goes`

---

### Task 7: The global reverb and the master fader

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs` (`GlobalMix`'s master gain and the global reverb's four)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (the global instance, the master gain)
- Test: `rust/crates/acid-app/tests/mixer.rs`

**Interfaces:**
- Consumes: Task 6's sends and `Reverb`.
- Produces: `GlobalMix { master, master_peak, reverb_on, reverb_size, reverb_damp, reverb_predelay }`, all atomics; the mixer's `global: Reverb` built in `new`; the master gain `master_volume(global.master.get())` applied after the global wet and before the limiter.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_global_send_puts_every_strip_into_one_shared_reverb() {
    // One strike per strip, own reverbs off, global send open: after the machines have stopped the master still
    // carries a tail, and with the global send shut it does not.
    let tail_energy = |global_send: f32| {
        let rack = rack_of(2);
        for device in rack.devices() {
            device.state.set_transport(Transport::Playing);
            device.state.global_send.set(global_send, Ordering::Relaxed);
        }
        let global = rack.global_arc();
        global.reverb_on.store(true, Ordering::Relaxed);
        global.reverb_size.store(0.9, Ordering::Relaxed);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        mixer.render(&mut l, &mut r);
        for device in rack.devices() {
            device.state.set_transport(Transport::Stopped);
        }
        let mut energy = 0.0f32;
        for _ in 0..200 {
            mixer.render(&mut l, &mut r);
            energy += l.iter().map(|s| s * s).sum::<f32>();
        }
        energy
    };
    assert!(tail_energy(1.0) > tail_energy(0.0) * 10.0, "the global send must feed one shared tail");
}

#[test]
fn the_master_fader_scales_both_channels_and_is_not_a_second_strip_gain() {
    let peak_at = |master: f32| {
        let rack = rack_of(1);
        rack.set_transport(Transport::Playing);
        rack.global_arc().master.store(master, Ordering::Relaxed);
        let mut mixer = Mixer::new(RATE, MAX_BLOCK, rack.bus());
        let (mut l, mut r) = (vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]);
        mixer.render(&mut l, &mut r);
        (l.iter().fold(0.0f32, |m, s| m.max(s.abs())), r.iter().fold(0.0f32, |m, s| m.max(s.abs())))
    };
    let (l1, r1) = peak_at(1.0);
    let (l2, r2) = peak_at(0.5);
    assert!((l2 / l1 - 0.25).abs() < 0.02, "master_volume(0.5) is 0.25: {}", l2 / l1);
    assert!((r2 / r1 - 0.25).abs() < 0.02, "both channels, one gain");
}
```

- [ ] **Step 2: Run to fail**; **Step 3: Implement**; **Step 4: run the gates**; **Step 5: Commit** —
`feat(audio): one global reverb and a master fader`.

---

### Task 8: The `MIX` face

**Files:**
- Modify: `rust/crates/acid-app/src/ui/switches.rs` (`Switch::Mix`, `ALL`, `label`)
- Modify: `rust/crates/acid-app/src/ui/layout.rs` (`mixer_areas`, `strip_cells`, `master_cell`)
- Create: `rust/crates/acid-app/src/ui/mixer_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs` (`PanelState::mixer`, `states: Vec<Arc<SharedState>>`, `global: Arc<GlobalMix>`, `draw_panel` branching, `repaint_after`)
- Modify: `rust/crates/acid-app/src/main.rs` (`fill_mirrors` fills `states`, binds `global` once; `keep_the_session` uses `repaint_after`)
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs` (`Escape` leaves the mixer when no card is up; the `MIX` chip toggles)
- Test: `rust/crates/acid-app/tests/mixer_live.rs` (create), using `common`

**Interfaces:**
- Consumes: `Switch::ALL`, `layout::layout`, the atomics of Tasks 3–7, `common::{screen, run_frame, click, painted_text}`.
- Produces: `pub fn mixer_areas(area: Rect) -> MixerAreas { strips: Rect, band: Rect }`; `pub fn strip_cells(area: Rect, count: usize) -> Vec<Rect>` (183 px wide, left to right, never stretched); `pub fn master_cell(area: Rect) -> Rect` (the right wall); `pub fn repaint_after(mixer: bool) -> std::time::Duration` (16 ms or 200 ms) in `ui`; `PanelState::mixer: bool`. And the surface's geometry, so the painter and the tests share one answer: `pub struct StripRects { strip, fader, meter, pan, mute }` and `pub fn strip_rects(area: Rect, count: usize) -> Vec<StripRects>` in `ui::mixer_panel`; Task 9 grows the struct with `verb`, `pre`, `post`, `global`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_switch_row_has_a_mix_key_and_it_toggles_the_face() {
    let ctx = Context::default();
    let mut panel = PanelState::default();
    let shared = SharedState::new();
    let at = switches::cell(layout(screen()).switches, Switch::Mix).center();
    click(&ctx, &mut panel, &shared, at);
    assert!(panel.mixer);
    click(&ctx, &mut panel, &shared, at);
    assert!(!panel.mixer);
}

#[test]
fn a_one_device_rack_keeps_its_strip_width_and_puts_the_master_at_the_wall() {
    let l = layout(screen());
    let area = layout::mixer_areas(l.knobs.area).strips;
    let cells = layout::strip_cells(area, 1);
    assert_eq!(cells.len(), 1);
    assert!((cells[0].width() - 183.0).abs() < 0.5, "a lone strip is not stretched");
    assert_eq!(layout::master_cell(area).right(), area.right());
}

#[test]
fn a_fader_drag_writes_the_volume_the_knob_writes() {
    // The round's central claim, as a test: one atomic, two views.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    let area = layout::mixer_areas(layout(screen()).knobs.area).strips;
    let fader = mixer_panel::strip_rects(area, 1)[0].fader.center();
    let before = shared.volume.get();
    drag_knob(&ctx, &mut panel, &shared, fader, -40.0);
    assert!(shared.volume.get() < before, "the fader moved the machine's own volume");
    // And the machine face reads the same number: no second level anywhere.
    panel.mixer = false;
    let _ = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    assert_eq!(panel.knobs.len(), Knob::ALL.len(), "the face's dials are the same machine");
}

#[test]
fn the_machines_are_gone_and_the_strips_are_there() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    let words = painted_text(&run_frame(&ctx, screen(), &mut panel, &shared, vec![]));
    assert!(!words.iter().any(|line| line == "CUT OFF"), "the knob row is gone with the machines");
    assert!(!words.iter().any(|line| line == "CLEAR"), "the performance row is gone too");
    assert!(words.iter().any(|line| line == "MIX"), "and the way back is on the switch row");
}

#[test]
fn the_top_bands_volume_knob_is_not_drawn_in_the_mixer() {
    // A click where the knob sits changes the volume on the machine face and does nothing in the mixer: the
    // knob is not painted there, so nothing is hit-tested.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState::default();
    let at = panel::volume_knob_rect(layout(screen()).top).center();
    click(&ctx, &mut panel, &shared, at);
    assert_ne!(shared.volume.get(), 1.0, "the face's knob is live");
    let before = shared.volume.get();
    panel.mixer = true;
    click(&ctx, &mut panel, &shared, at);
    assert_eq!(shared.volume.get(), before, "the mixer draws no second volume knob");
}

#[test]
fn escape_leaves_the_mixer_when_no_card_is_up() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut bank = acid_core::bank::PatternBank::factory();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let handled = dispatch::handle(
        dispatch::presses(&[escape], DeviceKind::Acid)
            .pop()
            .expect("an Escape press"),
        &mut panel,
        &shared,
        &mut bank,
    );
    assert!(!panel.mixer, "Escape gives the mixer up");
    assert!(matches!(handled, dispatch::Handled::Shortcut(_)));
}

#[test]
fn the_master_fader_drag_writes_the_global_master() {
    // The master fader is the global mix's one gain: a drag on it moves `GlobalMix::master`, not a strip's volume.
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    let global = Arc::clone(&panel.global);
    let area = layout::mixer_areas(layout(screen()).knobs.area).strips;
    let cap = layout::master_cell(area).center();
    // Press on the cap, pull it 40 px down over three frames, release. (There is no `common::drag`; press and
    // release are the harness's, frames are `run_on`.)
    run_on(&ctx, &mut panel, &shared, vec![press(cap, Modifiers::NONE)]);
    for step in 1..=3 {
        let at = Pos2::new(cap.x, cap.y + 40.0 * step as f32 / 3.0);
        run_on(&ctx, &mut panel, &shared, vec![Event::PointerMoved(at)]);
    }
    run_on(&ctx, &mut panel, &shared, vec![release(Pos2::new(cap.x, cap.y + 40.0))]);
    assert!(global.master.get() < 0.99, "the master fader moved the global gain");
    assert_eq!(shared.volume.get(), 1.0, "and not a strip's volume");
}
```

- [ ] **Step 2: Run to fail** — `cargo test --workspace --test mixer_live` → FAIL, no `Switch::Mix`, no `mixer_panel`.

- [ ] **Step 3: Implement** — the face per the spec's drawing: `draw_panel` calls `mixer_panel::draw` instead of the knob/perform/steps bands when `state.mixer`; each strip draws its name (from `state.states[i]`'s device name — the name lives on `Device`, so the strip band's `cells` mirror supplies it), a meter column from `state.states[i].peak.get()` with a decayed hold, a fader (`egui::Id` `"mix-fader-{i}"`, a relative drag on the existing `PanelState::drag`), pan, mute (the existing `set_mute`), and — Task 9 — the sends. `switch_key` gains the `Mix` arm; `Escape`'s ladder gains the mixer at the bottom.

- [ ] **Step 4: Run the gates** — as Task 1, plus `./docs/guide/check.sh` only if the book moved (it does not yet).

- [ ] **Step 5: Commit** — `feat(panel): a MIX face with four strips and a master`

---

### Task 9: The sends, the PRE/POST key, and the reverb band

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (`Control` entries for every new control)
- Modify: `rust/crates/acid-app/src/ui/help.rs` (the card's mixer lines)
- Test: `rust/crates/acid-app/tests/mixer_live.rs`, `rust/crates/acid-app/src/ui/tips.rs`'s tests

**Interfaces:**
- Consumes: Task 8's strips, `tips::Control`, `tips::hover`.
- Produces: `StripRects` grows `verb`, `pre`, `post`, `global`; `pub struct BandRects { track_on, track_size, track_damp, track_predelay, global_on, global_size, global_damp, global_predelay }` and `pub fn band_rects(area: Rect) -> BandRects` in `ui::mixer_panel`. The test file grows one local helper beside the others — `fn drag_knob(ctx, panel, shared, at, dy)` (press, three moved frames, release, as the master-fader test does) — because the knob drag is a relative one and the harness has no `drag`.
- Produces: the eight `tips::Control` variants the face needs (`MixFader`, `MixPan`, `MixVerbSend`, `MixVerbPre`, `MixGlobalSend`, `MixMute`, `MixTrackReverb`, `MixGlobalReverb` — the implementer may split the reverb's four into one entry per knob if the tip table reads better that way).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn the_verb_send_knob_writes_its_atomic_and_pre_post_is_one_switch() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    let area = layout::mixer_areas(layout(screen()).knobs.area).strips;
    let strip = mixer_panel::strip_rects(area, 1)[0];
    // The PRE/POST pair is one switch: clicking PRE sets `verb_pre`, clicking POST clears it.
    click(&ctx, &mut panel, &shared, strip.pre.center());
    assert!(shared.verb_pre.get(), "PRE is the strip's pre-fader send");
    click(&ctx, &mut panel, &shared, strip.post.center());
    assert!(!shared.verb_pre.get());
    // The send knob is a drag on the same atomic the reverb reads.
    let before = shared.verb_send.get();
    drag_knob(&ctx, &mut panel, &shared, strip.verb.center(), 30.0);
    assert!(shared.verb_send.get() > before, "the VERB knob writes the send");
}

#[test]
fn the_reverb_band_names_the_selected_strip_and_its_keys_flip_their_atomics() {
    let ctx = Context::default();
    let shared = SharedState::new();
    let mut panel = PanelState {
        mixer: true,
        ..PanelState::default()
    };
    panel.states = vec![Arc::clone(&shared)]; // one strip, selected
    let output = run_frame(&ctx, screen(), &mut panel, &shared, vec![]);
    let words = painted_text(&output);
    assert!(words.iter().any(|line| line == "TRACK REVERB"), "the band names its section");
    assert!(words.iter().any(|line| line == "GLOBAL REVERB"));
    // The ON keys are hit-tested: the track's flips this strip's, the global's flips the global mix's.
    let band = mixer_panel::band_rects(layout::mixer_areas(layout(screen()).knobs.area).band);
    let before = shared.reverb_on.get();
    click(&ctx, &mut panel, &shared, band.track_on.center());
    assert_ne!(shared.reverb_on.get(), before);
}

#[test]
fn every_mixer_control_explains_itself() {
    // The same test style the card's other controls use: every entry answers, in ASCII, with a sentence.
    for control in [
        Control::MixFader,
        Control::MixPan,
        Control::MixVerbSend,
        Control::MixVerbPre,
        Control::MixGlobalSend,
        Control::MixMute,
        Control::MixTrackReverb,
        Control::MixGlobalReverb,
    ] {
        let tip = control.tip();
        assert!(!tip.title.is_empty(), "{control:?} has no title");
        assert!(tip.title.is_ascii(), "{control:?} is not ASCII");
        assert!(tip.what.split_whitespace().count() >= 3, "{control:?} has no sentence");
    }
```

- [ ] **Step 2: Run to fail**; **Step 3: Implement**; **Step 4: run the gates and `./docs/guide/check.sh`** (the help card moved, so the guide's help screenshot may need a retake — check `img/README.md`'s row and retake it if the card's lines changed); **Step 5: Commit** —
`feat(panel): the mixer's sends, pre/post, and the two reverb sections`.

---

### Task 10: The save file

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs` (`SAVE_VERSION = 15`, `Mix`, `GlobalMix`, the song and rack documents, `sanitize`)
- Modify: `rust/crates/acid-app/src/device.rs` (`rack_to_saved` / `from_saved` carry the mix; `Rack::from_saved` writes the atomics)
- Test: `rust/crates/acid-app/tests/persist.rs`, `rust/crates/acid-app/tests/restore.rs`

**Interfaces:**
- Consumes: every atomic of Tasks 3–7.
- Produces: `pub struct Mix { pan, verb_send, global_send, verb_pre, reverb_on, reverb_size, reverb_damp, reverb_predelay }` and `pub struct GlobalMix { master, reverb_on, reverb_size, reverb_damp, reverb_predelay }` in `persist`, both `#[serde(default)]`; `SavedDevice::mix: Mix`; `SavedState::global: GlobalMix`; the rack document carries the same two.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_v14_file_loads_at_todays_sound_and_a_v15_mix_round_trips() {
    // A v14 byte string (the existing pin) loads; every mix atomic is its default (sends 0, pan 0, master 1.0).
    // Then set a mix, save, load, and compare each field.
}

#[test]
fn sanitize_clamps_a_wild_mix() {
    // pan 9.0 → 1.0, verb_send -2.0 → 0.0, reverb_size NaN → the default, master 4.0 → 1.0.
}

#[test]
fn a_bank_carries_no_mix() {
    // A bank is patterns and the machine they were written for: its bytes are unchanged from v14's shape (no
    // mix field), and a bank a v15 build saves loads in a v15 build.
}

#[test]
fn a_rack_file_carries_the_mix() {
    // `rack_to_saved` and the rack document both carry the mix: save a rack, change pan and a send, load it
    // back, and every field matches — the global mix too.
}
```

- [ ] **Step 2: Run to fail**; **Step 3: Implement**; **Step 4: run the gates**; **Step 5: Commit** —
`feat(persist): the mix travels with the song and the rack, at SAVE_VERSION 15`.

---

### Task 11: The book and the ear

**Files:**
- Create: `docs/guide/src/24-the-mixer.md`
- Modify: `docs/guide/src/SUMMARY.md`, `docs/guide/src/05-the-three-cards.md` (cross-reference), `docs/guide/src/20-reference.md` (the control table and the new words), `docs/guide/src/img/README.md` (row + session log), `docs/guide/check.sh` (the facts worth pinning), `EAR_TESTING.md`
- Create: `docs/guide/src/img/mixer.png`

**Interfaces:** none in code.

- [ ] **Step 1: Write the page** — the face, the strips, the two sends, what `PRE`/`POST` means, the two reverbs, the mute rule (a muted strip stops feeding; a `PRE` send keeps feeding), and the mono-output fold-down sentence. Name controls as the face spells them.
- [ ] **Step 2: Take the screenshot** the way `AGENTS.md` says: fresh `TAKKA_ACID_DATA_DIR`, an `Xvfb` whose `getdisplaygeometry` says `2000 1400` or more, `getwindowgeometry` `1960x1340`, click `MIX`, park the pointer, `import -window`. Check the size before trusting it.
- [ ] **Step 3: Pin the facts** — `check.sh` gains `MIX`, `TRACK REVERB`, `GLOBAL REVERB`, `PRE`, `POST` and the mute sentence's wording.
- [ ] **Step 4: The ear check** — `EAR_TESTING.md` gains: a song at every send zero and pan centred sounds as it did before the round; then the same bar with one strip's verb send open and `SIZE` swept from small to large.
- [ ] **Step 5: Run the gates and commit**

```bash
cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check
cd .. && ./docs/guide/check.sh
git add -A && git commit -m "docs(guide): the mixer, its two sends, and the fold-down"
```

---

## Progress

- **The design is approved, nothing is built.** `01-the-track-mixer.md` is the approved design (2026-12-09); this plan argues from
  it and from nothing else. Every task above is unstarted, and the branch `phase-10-track-mixer` carries the design and the plan
  only.
- **The builder check** that read the design before it was approved asked eight questions; six were the executor's and are settled
  in the design (mute and the sends, the gain's owner, the limiter's per-sample gain, the fold-down, the sparse face, the meter
  clock); two were the player's and are answered there (the removed device's tail fades over 50 ms; strips keep their width).
- **Not yet in this plan, deliberately:** a branch review at the pull request (`AGENTS.md`).

### Tasks

- **Task 1 — the fader gain moves into the mixer.** Done. `Engine` no longer applies `VOLUME`: the field, the smoother,
  `set_volume`, `volume()` and the `Knobs::volume` entry are gone, and `Engine::is_quiet` is the snap condition that used to
  live in `set_volume`. `AudioRenderer::is_quiet` answers it for a 303 and `false` for a drum machine.
  `Mixer::Slot` keeps `volume: Smooth` and `render_slot` applies `master_volume(state.volume.get())` before the mute ramp.
  **Tests**, all in `tests/mixer.rs`: `the_fader_is_applied_once_and_a_full_fader_is_unity` (ratio 0.25),
  `a_fader_moved_on_a_stopped_303_reaches_the_next_hit_at_once` (0.5 on the square taper is a quarter),
  `a_fader_at_zero_is_exact_silence_on_a_303`, and `a_fader_jump_while_a_303_plays_ramps_rather_than_stepping`.
  **The mutation check:** with the engine's gain deleted and the mixer's not yet added, the first three fail with ratio 1.0 and a
  block that is not silence; the fourth fails on its ramp band. Then all four pass and the other 26 in the file still do.
  **Rulings, with their cost:**
  - **T1b — `is_quiet` is asked before `render_mono`, not inside the loop as the plan sketched.** A block that starts the
    transport is already playing when `render_mono` returns, so the plan's shape would never take the snap on the one block it
    exists for and `a_fader_moved_on_a_stopped_303…` would fail. Cost if wrong: none known; the condition is the same one
    `set_volume` used, read one statement earlier.
  - **T1c — the zero rule is kept.** `master_volume(0.0) == 0.0` is necessary and not sufficient: the plan's parenthetical
    would leave the smoother decaying towards zero rather than muting, and `a_fader_at_zero_is_exact_silence_on_a_303` and the
    drum test's "volume 0 mid-hit is exact silence" both fail without the snap. Cost if wrong: a fader at zero would fade out
    over 10 ms instead of muting.
  - **T1a — four callers of `Engine::set_volume` were outside the Files block.** `acid-core/tests/volume.rs` is deleted and
    its four claims re-proved through the mixer (silence at zero, the −12 dB taper, the ceiling, the ramp);
    `voice_integration` and `gain_staging` drop their `set_volume` calls and volume assertions;
    `demo_render::render_line` now renders its 303 through a one-device rack, which is the module's own "one render path".
    `tests/demo_levels.rs` still passes at its old numbers, which is the check that the level did not move.
  - **T1d — the plan's `Expected: FAIL — the ratio is 0.0625` is wrong.** Before this task the engine was the *only* gain, so
    the ratio was already 0.25 and the test passed. The RED is produced by deleting the engine's gain first, which is the first
    half of Step 3; that is the order this task was run in.
  - `one_device_through_the_mixer_is_the_device_it_was` now holds the fader at unity, because the bare renderer it compares
    against no longer has a gain at all. Cost if wrong: the pin would compare at the launch knob and fail by 0.64.
- **The book did not move.** The mixer is not on the face until Task 8; the `VOLUME` knob sounds as it did, and its page says
  what it said.
- **Task 2 — the linked limiter.** Done in `acid-core/src/limiter.rs`: `process_pair(left, right)` runs the existing envelope
  on `max(|l|, |r|)` and applies the one gain to both channels, each clamped to `±CEILING`; `process(x)` is now
  `process_pair(x, x).0`, so there is one body and one envelope rule rather than two that can drift.
  **Tests**, in `tests/limiter.rs` (the file already existed, so these are appended — ruling T2a):
  `a_centred_pair_is_sample_identical_to_one_channel` — `assert_eq!`, not a tolerance, because every existing song is centred
  and a centred mix must cost nothing; and `one_gain_holds_the_louder_channel_and_ducks_the_other_equally`, which compares the
  loud side against a limiter driven by that side alone, so "the loud side holds the ceiling" is measured and not assumed, and
  checks the quiet side moved by the same gain. **Watched RED first:** both failed to compile with `no method named process_pair`.
  The five existing limiter tests stay green, which is the check that one body did not change the mono path.
- **The book did not move** for Task 2 either: the limiter is not a control, and the guide makes no claim about the master
  ceiling that this changed.
- **Task 3 — the stereo bus, pan, and the fold-down.** Done. `Mixer::render_mono` is gone; `Mixer::render(left, right)` sums two
  channels, applies `pan_gains(state.pan.get())` to each strip's post-fader post-mute dry signal, and holds the pair under one
  `Limiter::process_pair`. `pan_gains` is the spec's balance law with unity at centre, documented with the 3 dB trade.
  `SharedState::pan` and `Parameters::pan` carry the position. `audio::fold_frame(channels, l, r, frame)` writes a frame —
  `(L + R) / 2` on a one-channel device, `L`/`R` and silence past the second — and `Opened::spawn` is the only thing that knows
  how many channels there are; `RenderFn` is now `FnMut(&mut [f32], &mut [f32])`.
  **Tests:** `a_centred_strip_is_unity_in_both_channels` (`assert_eq!(l, r)`), `a_hard_left_strip_is_silent_on_the_right`, and
  `audio::tests::a_mono_device_hears_the_fold_down_and_never_double_the_mix` (mono is `x` and not `2x`; a hard-panned strip
  survives at 0.5; channels 3..6 are silent and not copies). **Watched RED:** the two mixer tests failed on `no field pan`/`no
  method render`, the fold test on `cannot find function fold_frame`.
  **The monaural helper:** the thirty tests in `tests/mixer.rs` that predate the bus keep their pan centred, where L == R, so
  they call one local `fn monaural(mixer, out)` that renders into a scratch right channel. It is one helper in one file, not a
  second `Mixer` entry point — `render_mono` is gone from the type, as the plan asked.
  **Nothing moved in the sound:** `one_device_through_the_mixer_is_the_device_it_was` and every exact-sample comparison in
  `tests/mixer.rs` still pass, which is the claim that a centred strip sums exactly as it did; `tests/demo_levels.rs` and
  `tests/no_alloc.rs` (1000 blocks at two devices, then with a drum machine) stay green.
- **The book did not move** for Task 3: mono fold-down is not visible until an output device with one channel is used, and the
  guide's devices page has no claim about channel counts yet. It gains the sentence in Task 11.
- **Task 4 — meters, and the global mix's home.** Done. `SharedState::peak` holds the strip's last block, post-mute and
  pre-pan; `device::GlobalMix` holds the master fader and the master meter, `Rack` owns one and `BusState` carries an `Arc` of
  it, so a knob move costs the bus no publish. `Rack::global_arc` hands the panel the same cells. `Mixer::render` accumulates
  one peak per slot across the block's chunks — a `Vec` sized `MAX_DEVICES` at open, so nothing allocates per block — and
  publishes all of them plus `max(|L|, |R|)` after the limiter, once, at the end of the block.
  **Tests** in `tests/mixer.rs`: `a_strips_meter_reads_its_post_mute_peak` (the meter is the dry peak, compared against the
  left channel at a centred pan) and `a_muted_strip_meters_zero_and_the_master_still_moves`. **Watched RED:** `no field peak`.
  `tests/no_alloc.rs` stays green with two more relaxed stores a block, which is the design's own claim.
  **Ruling:** `BusState` gained a field, so all five places that build one name it. Three of them (a test in `midi::route`,
  one in `main`, one in `tests/mixer`) build `Arc::new(GlobalMix::default())` because they have no rack; `Rack::from_saved` and
  `Rack::publish` share the rack's own. Cost if wrong: a bus built by hand would meter into a mix nothing reads — which is what
  those three tests are: they never render.
- **Task 5 — the reverb.** Done in `acid-core/src/reverb.rs`, registered as `pub mod reverb`. Eight parallel combs into four
  series allpasses per channel, right channel offset by the scaled `STEREO_SPREAD`; `SIZE` → comb feedback `0.70…0.98`; `DAMP`
  → the comb's one-pole coefficient at `0.4 ×` the knob; `PRE-DELAY` → one mono line, read before it is written, up to 100 ms;
  an alternating `±1e-20` in each feedback path; `INPUT_GAIN` Freeverb's 0.015 so a wet-only send lands near unity. Everything
  the reverb needs is laid out in `new`; `process` allocates nothing.
  **Tests** in `tests/reverb.rs`: `a_bypassed_reverb_is_exact_silence`, `an_impulse_rings_a_stereo_tail_that_never_goes_non_finite`
  (finite, and `left != right`, so the tail is not a mono line written twice), `a_bigger_size_rings_longer_and_switching_off_clears_it`
  (energy past 12 000 samples > 4×, then off→on replays nothing), `a_decayed_tail_reports_silent` (the plan's `480_00 / 10` fixed
  to `4_800` — ruling T5a), and one the plan did not name, `a_pre_delay_pushes_the_onset_back`, because `PRE-DELAY` was otherwise
  untested and a knob with no test is a knob nobody can refactor. **Watched RED:** `unresolved import acid_core::reverb`, then
  `no module`.
  **Ruling T5b — `is_silent` counts the *input* as well as the output.** The plan says "every comb's output has been below 1e-6
  for the last block", but a comb's onset is a delay away: a reverb that has just been fed reports `silent` for the block that
  holds the start of its tail, and a mixer that skips on that answer would drop the attack. `a_decayed_tail_reports_silent`
  caught it. Cost if wrong: a reverb with an inaudible input is not skipped, which costs a few multiply-adds and no sound.
  **One rewrite:** the first draft of `reverb.rs` was written before `tests/reverb.rs` existed and was deleted and re-derived
  after the tests failed. Worth recording because the tests then found two things the draft had wrong (the array indexing and
  the `is_silent` rule), which is the point of writing them first.
- **The book did not move** for Task 5: the reverb has no controls on the face until Task 9.
- **Task 6 — the strip reverbs, the sends, and the dying tail.** Done. `SharedState` gains `verb_send`, `verb_pre`, and the
  strip reverb's four; `Parameters` mirrors them. `Slot` gains `reverb: Reverb`, `verb: Smooth` and the three buffers the send
  needs (send, wet L/R), laid out in `reconcile` — the allocation that path already had, named in the code. `render_slot` is now
  the whole strip chain: machine → pre tap → fader → mute → post taps → dry and meter, with the send taken from the machine for
  `PRE` and from the dry tap for `POST`. `Mixer` gains `orphans: Vec<Option<Orphan>>` sized `MAX_DEVICES` in `new`, two wet
  buffers, and `bury()`; `reconcile` moves a dropped slot's reverb there and `render` fades its return to zero while it decays,
  then clears the slot. `pub const REVERB_DYING_MS = 50.0`; `Mixer::orphan_capacity()`.
  **Tests** in `tests/mixer.rs`: `a_pre_fader_send_feeds_the_reverb_while_the_strip_is_muted`,
  `a_post_fader_send_dies_with_the_mute`, `a_removed_devices_reverb_fades_in_fifty_ms_without_a_click` (the biggest step across
  the removal is within 1.5× of the steps the tail was already making, and past the fade there is nothing),
  `the_orphan_pool_is_sized_once`. **Watched RED:** `no field verb_send` (etc.), then the post-fader test failed at 1.45e-11
  until rulings T6c and T6d below.
  **Rulings, with their cost:**
  - **T6a — a rack cannot be emptied**, so the plan's `rack.remove(0)` on `rack_of(1)` is `RemoveError::LastDevice`. The test
    uses `rack_of(2)`, turns the first device's fader to zero so its dry sound cannot be what the boundary measures, and removes
    the ringing one. Cost if wrong: the boundary would measure the surviving device instead of the fade.
  - **T6b — the fade is a linear counter, not a `Smooth`.** A one-pole only *approaches* zero, and the spec says the orphan is
    "then dropped": `gain`/`step` reach zero exactly after `REVERB_DYING_MS`, so there is an end to drop. Cost if wrong: the
    return would approach silence instead of reaching it, and the pool would never free a slot.
  - **T6c — the mute smoother now snaps to exactly zero.** With a one-pole alone the mute sticks at the smallest denormal
    (1e-43), which left a denormal in every sample of a muted strip *and* made "is anything being sent" permanently true, so a
    post-fader send kept a reverb running on nothing and the tail never reached the silence the test asks for. Cost if wrong: a
    muted sample would carry 1e-43 instead of 0 — inaudible, but a denormal on every sample of every muted strip, and the
    reverb-skip gate would never close.
  - **T6d — `feeding` is `>= reverb::SILENCE`, not `!= 0.0`.** The reverb's own floor, exported, so "is anything being sent" and
    "is the tail dead" are asked with the same number. Cost if wrong: a send 1e-7 loud would not build a tail — inaudible.
  - The plan's tests write `state.verb_send.set(1.0, Ordering::Relaxed)`; this repo's `AtomicF32` takes one argument and its
    `AtomicBool` needs `store`. Adjusted to the house API, not the other way round.
- **The book did not move** for Task 6: the mixer is still not on the face, and the guide has no page about sending to a
  reverb until Task 11 writes it.
- **Task 7 — the global reverb and the master fader.** Done. `device::GlobalMix` grows the global reverb's four (`reverb_on`,
  `reverb_size`, `reverb_damp`, `reverb_predelay`); `SharedState` and `Parameters` grow `global_send`, the post-fader send every
  strip has into the one shared instance. `Mixer` owns `global: Reverb` plus its send and wet buffers, laid out at open because it
  belongs to no slot, and `master_fader: Smooth`; `render` sums every strip's post-fader send into one buffer, feeds the global
  reverb after all the strips, adds its wet to both sides, and applies `master_volume(global.master.get())` **after** every
  return and **before** the linked limiter.
  **Tests** in `tests/mixer.rs`: `a_global_send_puts_every_strip_into_one_shared_reverb` (the tail's energy with the sends open
  is more than 10× what it is with them shut, so the send is what feeds it) and
  `the_master_fader_scales_both_channels_and_is_not_a_second_strip_gain` (0.5 → 0.25 on both channels). **Watched RED:**
  `no field global_send`, `no field reverb_on`.
  **Ruling T7a — the master smoother is seeded from the bus at `Mixer::new`.** It started at 1.0 and the test measured 0.998:
  the block's *peak* is the top of a ramp that begins at unity, so a mixer built for a session already at half master would
  open a fader-width too loud and ramp down. Seeded where the bus's value is, like every strip fader. Cost if wrong: a session
  opened at half master would be loud for ten milliseconds, and every meter would read it.
- **The book did not move** for Task 7: the mixer face is Task 8.
- **Task 8 — the `MIX` face.** Done. `Switch::Mix` (the eighth key; `label`, the tip table and `Switch::ALL` follow it), the
  mixer's geometry in `layout` (`mixer_areas`, `mixer_strip_cells`, `master_cell`, and the 262 + 8 + 136 = 406 px it takes over),
  `ui/mixer_panel.rs` (a strip's name, fader, meter, pan and mute; the master's meter and fader), `PanelState::mixer`/`states`/
  `global`, `draw_panel`'s branch (the console replaces the knob, performance and step bands, and the top band's `VOLUME` knob is
  not drawn), `MIX` toggling on the switch row, `Escape` giving the console up at the bottom of its ladder, `ui::repaint_after`
  (16 ms with the mixer up, 200 ms otherwise) wired into `keep_the_session`, and `main::fill_mirrors` filling `states`/`global`
  from the rack.
  **Tests:** `tests/mixer_live.rs`, all ten green — the MIX toggle; a one-device rack's strip width and the master at the wall;
  the machines gone and `MIX`/`PAN` painted instead; the top band's `VOLUME` knob hit-testing nothing; `Escape` leaving; a fader
  drag writing `SharedState::volume` (the round's central claim); the master fader writing `GlobalMix::master` and not a strip's
  volume; a strip's meter lighting from its published peak; a click on a strip selecting that device; and the
  `MIX`/`MIX FADER`/`MIX MUTE` tips.
  **The red one, and what it actually was.** `a_fader_drag_writes_the_volume_the_knob_writes` left `SharedState::volume` at 0.8:
  the drag never reached the fader. Neither hypothesis held — the strip's `Sense::click()` was not stealing the pointer and
  egui's drag threshold was crossed on the first moved frame. **The size was wrong:** the test measured its rects at
  `design_screen()` (980 × 670) and drove its frames at `screen()` (980 × 560), where the face letterboxes to 0.836 and the panel
  starts at x ≈ 80, so the fader's design-pixel centre (37, 226) landed *off the panel entirely*. `drag_knob` now runs its
  frames at `design_screen()`, the size its callers point at, and says so above its own signature.
  **The master-fader test was passing for nothing.** It asserted `master > 0.99` while the master opens at exactly 1.0, so it
  would have passed with the drag reaching nothing at all — it was green before the fix. It now drags **down**, asserts
  `< 0.9` and pins the launch value first, so the only way it passes is the drag arriving.
  **Two tests the spec names and the plan's Step 1 list did not:** `a_strips_meter_lights_the_segments_its_peak_reaches` and
  `clicking_a_strip_selects_that_device`. The meter hears nothing back, so its assertion is on the paint: a `painted_rects`
  walker joined `painted_text` in `tests/common` (one shape walker per kind, rule 11) and the test counts the segments whose fill
  differs from the column's dark fill — 0 of 16 at silence, 15 at a peak of 0.9. The strip click asserts
  `device_request == Some(Request::Select(1))` from the second strip, which is the strip band's own request.
  **Rulings, with their cost:**
  - **T8c — the MIX key needs a tip.** Task 9 owns the mixer's tip entries; `Control::Mix`, `MixFader` and `MixMute` land here
    because the key and the two controls are drawn here and `tips::Control` has no `_` arm to fall into. Task 9 adds the rest
    (`MixPan`, `MixVerbSend`, `MixVerbPre`, `MixGlobalSend`, `MixTrackReverb`, `MixGlobalReverb`).
  - **T8d — the mixer's geometry tests use `design_screen()`, not `screen()`.** 183 px is a design-pixel figure and `screen()`'s
    980 × 560 letterboxes the face to a 0.84 scale, where a strip is 153 px and the plan's assertion would fail for the right
    reason at the wrong size.
  - **T8f — a rect measured at one size and a frame run at another is a test that points at nothing.** The inverse of T8d, and
    the bug the round's central test spent a session on: every `drag_knob` frame runs at `design_screen` because every rect its
    callers hand it was measured there. Cost if wrong: a control that only works at the design size would pass — which is the
    whole face at every scale (`ui::layout::scale`, 0.65 … 1.6), so the risk is a hit-test bug outside the design size, and
    `tests/knob_live.rs` and the card's own tests still drive `screen()` where they measure at `screen()`.
  - **T8e — the switch row is now one key wider than the transport row.** `ui::transport`'s test pinned "two rows of seven"; the
    design says the switch row widens by itself, so the invariant becomes "the switch row is exactly one key wider, and the
    transport row keeps its seven". A second MIX beside the transport keys would be two doors to one room, and the grids now
    read as two rather than one — a face change the design accepted when it put MIX on the switch row.
  - **A stale blocker in `midi::route`.** The review tooling recorded "L209 missing field `global`" while `BusState` was being
    extended. It is not live: `cargo check --workspace --all-targets` reports zero errors, `midi::route`'s own thirteen tests
    pass, the primary Rust LSP reports the file clean, and line 212 of the file is that `global` field. Recorded here so a later
    session does not chase it again.
  - **`tests/no_alloc.rs` failed once under the full workspace run and passed alone and on the next run.** "steady-state
    rendering allocated 4 times" with no change to the audio path in this session — the counting allocator is process-global and
    the harness's own threads can allocate inside the measurement window. A pre-existing flake, not this branch's; recorded
    rather than papered over. Cost if wrong: a real audio-path allocation could hide behind the same signature, so the next time
    it fails it should be re-run alone first and only then chased.
- **Task 9 — the sends, the PRE/POST key, and the reverb band.** Done. `StripRects` grew `verb`, `global`, `pre` and `post`, and the
  strip was re-stacked into one 262 px ladder (name, fader + meter, `PAN`, the two sends, the tap pair, `MUTE`); `band_rects` and
  `BandRects` are the reverb band's geometry — two rows, each a heading, `SIZE` `DAMP` `PRE-DELAY` and `ON`; `mixer_panel` gained
  `Send` (one enum, one match, so the two send knobs cannot be wired to each other's atomic), `VerbKnob`, `VerbParams` (implemented
  by `SharedState`, by `GlobalMix`, and by `NoVerb` for the panel's first frame) and `paint_key` (one keycap for `PRE`, `POST`,
  `MUTE` and both `ON` keys). The track row draws the **selected** strip's reverb and its heading carries that strip's name.
  **Tests**, all in `tests/mixer_live.rs`: `the_send_knobs_write_their_atomics_and_pre_post_is_one_switch` (PRE sets `verb_pre`,
  POST clears it, a `VERB` drag writes `verb_send` and not `global_send`, a `GLB` drag writes `global_send`) and
  `the_reverb_band_names_the_selected_strip_and_its_keys_flip_their_atomics` (`TRACK REVERB`, `GLOBAL REVERB` and the strip's name
  painted; the two `ON` keys flip two different atomics; the two rows' `SIZE` knobs write two different reverbs), plus the tip list
  grown to nine. **Watched RED:** `cannot find function band_rects`, `no field pre`/`post`/`verb`/`global`, then the missing tips.
  **Rulings, with their cost:**
  - **T9a — the strip's rows were re-stacked.** Task 8's column put `PAN` at 200…234 and `MUTE` at 222…252, overlapping by 12 px;
    the mute won the overlap because it was hit-tested last. Sends have to live in the same 262 px, so the ladder is now
    name 6…22, fader 30…140, `PAN` 144…180, sends 184…218, `PRE`/`POST` 222…238, `MUTE` 242…258. Cost if wrong: a control one
    row lower than the design's sketch, and no two hit areas overlapping.
  - **T9b — a knob's clamp comes from what it writes, not from its caption.** `knob_cell` decided `PAN`'s −1…1 range by testing
    `label == "PAN"`, a second mapping between a control and its range keyed on a string; `KnobSource` now answers `range()` and
    the caption is only painted. Cost if wrong: a knob whose source lies about its range would be clamped wrongly — which the
    drag tests in `tests/mixer_live.rs` and the reverb's own ranges (`0…1`) both pin.
  - **T9c — one tip per reverb row, and a `MixMaster` the plan did not name.** The plan offered one entry per reverb (or four);
    one per row is what reads best, since `SIZE`, `DAMP`, `PRE-DELAY` and `ON` are one section. `MIX MASTER` joined them because
    the master fader is a control the pointer can land on and every such control has words (`AGENTS.md`), and the strip's own
    click borrows `DeviceCell`'s tip: it is the same `Select` request.
  - **T9d — the help card carries three mixer lines, not four.** Four did not fit at 0.65× (437.97 px against 430.3), and the
    card's fit is a test. The three that stayed name the swap, the strip, and the tap: `PRE/POST`'s meaning and the reverb
    vocabulary are the tips' and the book's job.
  - **The book moved: `help-card.png` was retaken**, the documented way, because three of its lines are new. `img/README.md` has
    the session and the row. `switches.png` is stale for Task 8's eighth key and is retaken with the mixer's own picture in
    Task 11 — recorded here so it is not lost.

- **Task 10 — the save file.** Done. `SAVE_VERSION` is 15. `persist::Mix` (pan, the two sends, `verb_pre`, the reverb's four) rides on
  `SavedDevice`, and `persist::GlobalMix` (master, `reverb_on`, size, damp, pre-delay) on `SavedState` and on `RackDocument`; both are
  `#[serde(default)]` and both are appended after every field an older build knows. `sanitize` gained `sanitize_mix`,
  `sanitize_device_mix` and one `sane(value, low, high, fallback)` — a NaN becomes the field's default, never a silent mute — and one
  reader/writer pair per struct (`mix_from`/`apply_mix`, `global_mix_from`/`apply_global`) so a save and a load cannot answer a field
  differently. `apply_device` writes a strip's mix; `Rack::from_saved` and `replace_devices_from` write the rack's, the first **before**
  the bus is published so a session opened at half master opens at half master rather than ramping down from it.
  **Tests.** `tests/persist.rs`: `a_v14_file_loads_at_todays_sound_and_a_v15_mix_round_trips` (the v14 bytes are this build's own
  document with `global` and every device `mix` removed, so the fields really are absent), `sanitize_clamps_a_wild_mix`,
  `a_bank_carries_no_mix` (the bytes contain neither word, and a v14 bank still loads), `a_rack_file_carries_the_mix` (through
  `save_rack`/`load_rack` and on into `Rack::from_saved`'s atomics), and `the_files_defaults_are_the_launch_position`, which is what
  holds `persist::Mix::default` to `SharedState::new`. `tests/restore.rs::what_the_app_saves_is_what_it_restores` grew the road `main`
  actually travels: a rack out through `rack_to_saved`, onto disk, back through `Rack::from_saved`. `the_save_version_is_pinned_at_fifteen`
  replaced the v14 pin, and now asserts `kit` < `devices` < `global` in the bytes. `tests/rack_recall.rs`'s fixtures carry a mix a default
  would not produce. **Watched RED:** `cannot find GlobalMix in persist`, `no field mix`/`global`, then the pinned-version test.
  **Rulings, with their cost:**
  - **T10a — a one-device document built by `shared_to_saved` carries no device mix.** The flat fields are the frozen version-11
    mirror and there is no flat `mix` (a second copy of device 1's mix is exactly the two-places-answer-one-question bug). Every save
    the app writes goes through `rack_to_saved`, which carries the mix on each device and the rack's own; the one-device document is
    what a test builds, and `what_the_app_saves_is_what_it_restores` now proves the real path end to end. Cost if wrong: a caller that
    saved a session through `shared_to_saved` would lose its pan and sends — the only such callers in the tree are two tests, and this
    is written down here so the next one knows.
  - **T10b — the defaults are written twice and bound by a test.** `SharedState::new` has the numbers and `persist::Mix::default` has
    them again, because `state` may not depend on `persist`. `the_files_defaults_are_the_launch_position` compares the two by value, so
    a default changed in one place fails the suite instead of quietly changing the sound of every song written before the mixer.
  - **The book did not move for Task 10**: the save file is not a page. `24-the-mixer.md` says the mix travels with the song and the
    rack in Task 11, and nothing in the guide claimed where a pan was kept before this round.

- **Task 11 — the book and the ear.** Done. `docs/guide/src/24-the-mixer.md` is the page: the `MIX` swap, a strip control by
  control, the fader being `VOLUME`, the pan law and its 3 dB trade, the two sends, `PRE`/`POST` with the mute sentence
  (`Muting a strip stops it feeding a reverb; it does not empty one.`), the two reverbs with `SIZE`/`DAMP`/`PRE-DELAY`/`ON` and the
  50 ms dying tail, the master and the linked limiter, the mono fold-down, and what is saved. `SUMMARY.md` lists it under *Making a
  sound*; page 04's switch row went from "seven keys, five of them work" to eight and six, with `MIX` named; page 05's Escape ladder
  gained the console as its last rung; page 18 points a rack's levels at the console; page 20 gained an **On the mixer** gesture
  table, a paragraph of the console's words in "The words the panel prints", `MIX` in the key list, and the mix in both file rows.
  `check.sh` pins `MIX`, `TRACK REVERB`, `GLOBAL REVERB`, `PRE`, `POST`, `MASTER`, the mute sentence, the fold-down's 6 dB and the
  v14 promise.
  **Two pictures, the documented way.** `switches.png` was stale from Task 8 (the row gained its eighth key) and was retaken first,
  before anything was pressed, so `MIX` is unlit; `mixer.png` is new: a first run with a second `ACID` added through the picker, the
  console up, `MIX` lit, the pointer parked at 1990,1390, the whole 1960 × 1340 window uncropped. `img/README.md` has both rows and
  the session, including the first `mixer.png` attempt that was thrown away because it toggled a console that was already up.
  **`EAR_TESTING.md`** gained "The mixer: does it move the sound it must not?" — eight checks, from a default session that must
  sound unchanged, through the fader/knob identity, the pan, the track reverb's `SIZE`/`DAMP`/`PRE-DELAY` and its `ON` clearing the
  tail, `PRE`/`POST` against the mute, the one global room, no clicks, and the master before the ceiling.
  **The wishlist was already done** in the design commit `faa9aa1`: the master-fader entry left and the two new entries arrived, so
  Task 11 changed nothing there.
  **One check.sh slip, fixed rather than weakened:** the v14 promise was first pinned as a phrase that wrapped across two lines, and
  the positive guards are per-file `grep -F`, not the flattened text the negative ones use — so the pin failed on a page that said
  it. The pin is now the half of the sentence that sits on one line.

- **The branch review, and what it changed.** A `reviewer` subagent that wrote none of this read the whole branch against the design
  and this plan (`AGENTS.md`'s rule) and reported two Important findings and eleven Minor ones. All thirteen were settled on the
  branch before the pull request; the two that changed behaviour were done test-first.
  - **The `Escape` ladder was inverted** (Important). The mixer rung sat *above* the waiting learn, while the design pinned it at the
    bottom, page 05 of the book listed it last, and `## Progress` claimed it was last — the code was the one thing that was wrong.
    `escape` now ends with the learn and then the console, its doc block names the console as the last rung, and
    `escape_leaves_the_mixer_when_no_card_is_up` grew the two-press assertion (a learn first, then the console) that was RED before
    the move. Cost if wrong: none known; the design and the book already said this.
  - **Nine of `Parameters`' twenty-one fields were read by nothing** (Important) — `volume`, `pan`, the two sends, `verb_pre` and the
    strip reverb's four. They were an invitation to wire a second `Smooth` over one knob, which is the bug Task 1 exists to prevent.
    They are deleted, and `snapshot`'s doc now says why the console's numbers are *not* in the snapshot: the mixer reads them off the
    same atomics with its own per-slot ramps, because the pre/post tap is taken from the *ramped* fader. Cost if wrong: a reader
    expecting one snapshot per block for the mix finds the mixer's own reads instead — which is where the ramps live.
  - **The guide's repaint figure was wrong**: "twenty times a minute" for a 200 ms clock, which is five times a second. Fixed;
    `check.sh` pins none of the timings, so nothing caught it but the review.
  - **`no_alloc` was measuring the harness, not the audio path.** It had failed twice this session with "steady-state rendering
    allocated 4 times" in the window that renders the *bare renderer*, and passed alone every time. The counter is now a
    `const`-initialised thread-local, so it counts the thread standing in for the callback and not the test harness's own threads;
    the doc says why. **Mutation-checked both ways:** a `vec![]` added to `AudioRenderer::render_into` fails it at 1000/1000 blocks
    (the counter still sees a real allocation), and the whole workspace ran green twice with it in place. Cost if wrong: an
    allocation made on a *different* thread from inside the audio path would not be counted — there is no such allocation, since the
    callback is one thread, and the mix path's `reconcile` runs on it too.
  - **The rest were the executor's to settle** (`AGENTS.md`: a duplicated mapping, a missing test, a doc that lies, a gap in a
    catalogue): the master column printed `MASTER` twice — one label now, and `mixer.png` was retaken because a picture with a word
    the face no longer paints is a contradiction; `every_mixer_control_explains_itself` was a hand-kept list of nine beside
    `tips::Control::ALL` that had already forgotten `MixMaster`, so it is deleted and the catalogue's generated test covers them;
    `only_the_first_two_are_engraving` now derives the live set from `Switch::ALL` instead of listing five; four doc comments still
    described mid-plan state ("arrive in task 6", "duplicates each mono sample"); `master_volume(k).sqrt()` for the master cap was
    `k` — the curve cancelled — and is now the value itself; the master-fader test compared against the literal `0.8` rather than the
    volume it captured; an unused `Context` in a test went; a click on the un-drawn `VOLUME` knob could still *pick it for a learn*,
    gated now on `!state.mixer` with `a_learn_cannot_pick_the_volume_knob_the_mixer_does_not_draw` RED first; and the two sanitizers
    are named for their types (`sanitize_global_mix` / `sanitize_device_mix`).
  - **`no_alloc` now runs with both reverbs live** — `reverb_on`, `verb_send = 1.0` and `global_send = 1.0` on every strip and the
    global reverb's `on` — because every earlier window had them bypassed, so the reverb's delay lines, the send and wet buffers and
    the orphan pass were outside the count. It stays green at 0 allocations per 1000 blocks.
  - **Checked and not changed:** `MIX` really is lit in `mixer.png` (its key face is `(25,25,25)` against `STEP`'s `(4,4,4)`, sampled
    from the file); the orphan fade's length scales with the sample rate but is only exercised at 48 kHz, recorded here as untested at
    a second rate rather than claimed.
