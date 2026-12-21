# Amp sim Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add `AMP` — a guitar-amp effect (`drive → tone → cab`) — as the first composite `Effect`, proving "one struct + one `impl Effect` + one catalogue row" and generalising the slot from three knobs to six over a two-page face.

**Architecture:** `Cab` (short FIR + biquad speaker emulation, mono in-place, allocated once) is a new core atom; `Amp { drive: Shaper, tone: Eq, cab: Cab }` composes them by value and implements `trait Effect`. The slot pipeline's hard-coded "3 knobs" becomes "6 knobs" across the trait, the slot, the save file and the face, and `AMP` is the first kind to use all six.

**Tech Stack:** Rust workspace (`acid-core` engine + `acid-app` egui panel), no new dependencies.

**Spec:** [`01-effect-and-instrument-traits.md`](01-effect-and-instrument-traits.md) — the Round 2 section, plus the six decisions recorded below (approved by the player 2026-12-21).

## Global Constraints

- `tests/no_alloc.rs` forbids allocation inside the render callback; the `Cab` FIR/history and every effect's buffers are allocated once at construction, never in `process`.
- The save file is a contract: `SavedSlot` field order/width is what older builds read; this round is the one `SAVE_VERSION` bump, and `tests/persist.rs` pins the bytes.
- No `_` arm on a catalogue enum: every `match` over `EffectKind`/`Engine` is written out in full, so `AMP` fails to compile everywhere a decision is owed.
- One list per fact: lengths derive from catalogues (`EffectKind::ALL.len()`, `EffectKind::knob_count()`), never a second hand-kept list.
- No `==` on a catalogue enum; no positional index maps; a `pub fn` has a caller.
- The effect face stays the same size for every kind: a 6-knob kind shows 3 knobs + a page key, never a taller column.
- Gates end every task green: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and `./docs/guide/check.sh` once the guide moves.

## What is wrong today

The slot pipeline hard-codes three knobs in five places that must agree, and none of them can express the amp sim:

- `acid-core/src/effect.rs` — `EffectParams { knobs: [f32; 3], .. }`, the trait contract.
- `acid-app/src/state.rs` — `FX_KNOBS: usize = 3` and `EffectSlot { knobs: [AtomicF32; FX_KNOBS], .. }`.
- `acid-app/src/persist.rs` — `SavedSlot { knobs: [f32; 3], .. }` and `saved_slot`/`apply_slot` reading/writing three.
- `acid-app/src/effects.rs` — `EffectKind::knobs() -> [&str; 3]`, `launch() -> [f32; 3]`.
- `acid-app/src/audio/mixer.rs` — `Engine::set` builds `EffectParams { knobs: [slot.knob(0..2)] }`.

Two more places clamp the knob count to 3 without owning it: `midi/performance.rs` line ~2520 `let index = usize::from(index).min(2);` (the `EffectKnob` target), and `automation.rs`'s `[Option<f32>; FX_KNOBS]` (which follows `FX_KNOBS` but whose guards must still hold). The face (`ui/mixer_panel.rs`) draws exactly three knob cells into `rects.knobs: [Rect; 3]`.

## The design, as decided

**The six knobs, page 1 → page 2** (captions as the face spells them):

1. `GAIN` → the `Shaper`'s drive; its own `TONE` and `BIAS` are pinned (tone open, bias 0 → symmetric clip).
2. `BASS` → `Eq` low shelf.
3. `MID` → `Eq` bell.
4. `TREBLE` → `Eq` high shelf.
5. `PRESENCE` → the `Cab`'s high shelf.
6. `MASTER` → the `Cab`'s output gain.

Launch (a fresh pick sounds like an amp, never silent): `[0.35, 0.5, 0.5, 0.5, 0.5, 0.7]`. `resets_knobs: true` (like `PUMP`): a 6-knob kind inheriting a 3-knob kind's positions would land `MASTER` at 0 — silence — so picking `AMP` brings all six to launch.

**Signal path is mono.** A guitar amp is one signal, so `Amp::process` (mono in → stereo out) chains: `drive.process(input, out_l, out_r)` (L=R) → `tone.process(out_l)` (Eq in place) → `cab.process(out_l)` (in place) → `out_r.copy_from_slice(out_l)`. The `Cab` is mono in-place like the `Eq`; nothing allocates, one `copy_from_slice` per block.

**Tone stack = reuse `Eq`** (120 Hz shelf / 1 kHz bell / 6 kHz shelf) as `BASS`/`MID`/`TREBLE`. No new tone-stack atom.

**`Cab` = a 64-tap FIR + two biquads.** The FIR is a fixed windowed speaker impulse (low resonance + the "boxy" mid) computed once at `new()` from constants, zero-mean and normalised; the biquads are a fixed lowpass for the sharp HF rolloff a 64-tap FIR cannot do, and a high shelf driven by `PRESENCE`. `MASTER` is a plain gain. No FFT, no dependency.

**The slot stores six knobs, fixed, not per-kind.** `EffectParams.knobs: [f32; 6]` (with `pub const MAX_KNOBS: usize = 6` in `effect.rs`), `FX_KNOBS = acid_core::effect::MAX_KNOBS`, `SavedSlot.knobs: [f32; 6]`, and the catalogue's `knobs()`/`launch()` become `[&str; 6]`/`[f32; 6]`. The eleven existing kinds append three empty captions (`""`) and three `0.0` launch values. This keeps "one shape for every kind" and makes the page count derivable.

**The two-page face is a page key.** For a kind with `knob_count() > 3`, one of the slot's two spare key rects becomes a `1·2` toggle; the three knob cells rebind to knobs 0–2 or 3–5. The page is **ephemeral view state** — not saved, not learnable, not a `KindSwitch` — and returns to page 1 whenever the slot's kind changes.

## Non-goals

- No full IR convolution (FFT / new dependency) — that is the deferred refinement.
- No player-facing routing change, no `Box<dyn>`, no per-kind variable-length storage.
- No change to the eight existing effects' sound or the eleven existing kinds' behaviour (their three real knob positions are unchanged; the three new ones are inert).
- No new instrument; `trait Instrument` is round 3.

## Tests that make it safe

- `acid-core/tests/cab.rs` (new): FIR is 64 taps; DC-blocked (a constant input settles to zero); `PRESENCE` at centre is flat; `MASTER` 0 silences, `MASTER` 1 passes ~unity; off is exact silence.
- `acid-core/tests/amp.rs` (new): the chain is drive→tone→cab (a hot input clips, the Eq bends a band, the cab rolls off the top); off is silence; `is_silent` and `clear` behave; the `Amp` satisfies `Effect` (a compile-time bound).
- `acid-app/src/effects.rs` test `the_finished_catalogue_is_pinned_in_order`: `ALL` now ends `.., Arpeggiator, Amp`; `Amp.knobs() == ["GAIN","BASS","MID","TREBLE","PRESENCE","MASTER"]`; `Amp.launch() == [0.35, 0.5, 0.5, 0.5, 0.5, 0.7]`; `Amp.index() == 11`; `knob_count()==6`, `pages()==2`; the eleven existing kinds' `knobs()` are their 3 captions plus `""` × 3.
- `acid-app/tests/persist.rs`: pins the new `SavedSlot` bytes (6 knobs) and the `SAVE_VERSION` = 40 document.
- `acid-app/tests/*_live.rs`: the amp face shows page 1's three captions, the `1·2` key flips to page 2, and the captions/kids route to the right slot knobs 0–5.
- The acceptance test: the amp was added as one struct + one `impl Effect` + one catalogue row (see Task 4).

## Review Focus

1. **A stale 3-knob assumption outside the five listed places** — a `.min(2)`, a `[f32; 3]`, a `knobs[0..3]`, or a `for i in 0..3` that the widening missed. The compiler catches array-size mismatches, but a `.min(2)` clamp does not fail to compile — grep for `min(2)` and `FX_KNOBS` after Task 3.
2. **`MASTER` at 0 makes a fresh `AMP` silent** — covered by `resets_knobs: true` and the launch positions; a pick must be heard.
3. **The page key must not be learnable or saved** — it is a view, not a `KindSwitch`; a learned `1·2` or a saved page would be a hidden setting.
4. **The cab must not allocate or denormal** — `process` touches only pre-allocated state and the caller's buffer; `tests/no_alloc.rs` stays green.
5. **A kind change must not strand a 6-knob kind's extra positions** — `set_kind` keeps the knob array intact and only `AMP` (and `PUMP`) resets, so switching away from `AMP` and back finds the six positions the hand left them at.

---

## Task 1: `Cab` atom

**Files:**
- Create: `rust/crates/acid-core/src/cab.rs`
- Create: `rust/crates/acid-core/tests/cab.rs`
- Modify: `rust/crates/acid-core/src/lib.rs` (declare `pub mod cab;`)

**Interfaces:**
- Produces: `pub struct Cab;` with `pub fn new(sample_rate: f32) -> Self`, `pub fn set(&mut self, on: bool, presence: f32, master: f32)`, `pub fn process(&mut self, block: &mut [f32])`, `pub fn is_silent(&self) -> bool`, `pub fn clear(&mut self)`. Constants `pub const FIR_LEN: usize = 64;`.

- [ ] **Step 1: Write the failing tests** in `tests/cab.rs` — `FIR_LEN == 64`; a constant input drives the output to (near) zero (DC blocked); a centred `PRESENCE` (0.5) with `MASTER` 1.0 passes a sine through at roughly unity gain at mid frequencies; `MASTER` 0.0 gives exact silence; off gives exact silence; `is_silent` is true when fresh/off.
- [ ] **Step 2: Run to verify they fail** — `cargo test -p acid-core --test cab` (no such test file).
- [ ] **Step 3: Implement `Cab`** in `cab.rs` — a `[f32; FIR_LEN]` impulse + a `[f32; FIR_LEN]` history ring, two biquads (fixed lowpass ~5–6 kHz corner; presence high shelf ~3 kHz, ±6 dB from the knob), a `master` gain, an `on` flag, and a silence counter. Compute the FIR once in `new()` (windowed decaying resonance, zero-mean, normalised) and store it; `process` reads only it and the history.
- [ ] **Step 4: Run to verify they pass** — `cargo test -p acid-core --test cab`.
- [ ] **Step 5: Commit** — `git add` and commit "acid-core: a Cab speaker-emulation atom".

## Task 2: `Amp` composite + `EffectParams` six-wide

**Files:**
- Create: `rust/crates/acid-core/src/effects/amp.rs`
- Create: `rust/crates/acid-core/tests/amp.rs`
- Modify: `rust/crates/acid-core/src/effect.rs` (`EffectParams.knobs` → `[f32; 6]`, add `pub const MAX_KNOBS: usize = 6;`)
- Modify: `rust/crates/acid-core/src/effects/mod.rs` (declare `pub mod amp;`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (the eight `Engine::set` `knobs:` literals gain three trailing `0.0` — this is the only app change, to keep the app compiling against the wider `EffectParams`)

**Interfaces:**
- Consumes: `cab::Cab` (Task 1), `effects::shaper::Shaper`, `eq::Eq`, `effect::{Effect, EffectCtx, EffectParams}`.
- Produces: `pub struct Amp { drive: Shaper, tone: Eq, cab: Cab }` with `pub fn new(sample_rate: f32) -> Self`, inherent `set`/`process`/`is_silent`/`clear`, and `impl Effect for Amp`. The `impl Effect::set` reads `p.knobs[0..6]` and pins the `Shaper`'s tone/bias.

- [ ] **Step 1: Widen `EffectParams`** — `knobs: [f32; MAX_KNOBS]` with `MAX_KNOBS = 6`; the existing eight effects compile unchanged (they read `p.knobs[0..3]`).
- [ ] **Step 2: Write the failing tests** in `tests/amp.rs` — a compile-time `fn assert_effect<T: Effect>() {}` instantiated with `Amp`; a hot sine through the amp clips (drive) and loses its top (cab); `MASTER` 0 silences; off is exact silence; `is_silent`/`clear` behave.
- [ ] **Step 3: Run to verify they fail** — `cargo test -p acid-core --test amp`.
- [ ] **Step 4: Implement `Amp`** in `effects/amp.rs` — compose `Shaper`/`Eq`/`Cab` by value; `process` chains drive → Eq(in place on `out_l`) → Cab(in place on `out_l`) → `out_r.copy_from_slice(out_l)`; `is_silent` is `drive.is_silent() && cab.is_silent()`; `clear` clears all three. Register `pub mod amp;`.
- [ ] **Step 5: Pad the mixer's `Engine::set`** — each `EffectParams { knobs: [a, b, c] }` becomes `[a, b, c, 0.0, 0.0, 0.0]` (the slot is still three-wide until Task 3).
- [ ] **Step 6: Run the core suite** — `cargo test -p acid-core` green; then `cargo check -p acid-app --all-targets` green.
- [ ] **Step 7: Commit** — "acid-core: an Amp composite effect and a six-knob EffectParams".

## Task 3: Six knobs everywhere — slot, save, automation, performance, catalogue, face

**Files:**
- Modify: `rust/crates/acid-app/src/state.rs` (`FX_KNOBS = acid_core::effect::MAX_KNOBS`; `EffectSlot.knobs` wide; `EffectSlot::new` stores six)
- Modify: `rust/crates/acid-app/src/persist.rs` (`SavedSlot.knobs: [f32; 6]`; `saved_slot`/`apply_slot` loop six; `SAVE_VERSION` 39 → 40)
- Modify: `rust/crates/acid-app/src/effects.rs` (`knobs()`/`launch()` → `[&str; 6]`/`[f32; 6]`; eleven kinds append three empty captions/zeros; add `knob_count()` and `pages()`; update the pin test)
- Modify: `rust/crates/acid-app/src/automation.rs` (guards follow `FX_KNOBS`; `[Option<f32>; FX_KNOBS]` follows)
- Modify: `rust/crates/acid-app/src/midi/performance.rs` (`.min(2)` → `.min(FX_KNOBS - 1)` for `EffectKnob`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Engine::set` reads `slot.knob(0..6)` — undo the Task 2 padding)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (the two-page face: `draw_plain_row`/`draw_midi_row` iterate the page's three of six, draw a `1·2` page key in a spare rect when `pages() > 1`; page state lives in `PanelState`, resets on kind change)

**Interfaces:**
- Consumes: `acid_core::effect::MAX_KNOBS` (Task 2).
- Produces: `EffectKind::knob_count(self) -> usize` (non-empty captions), `EffectKind::pages(self) -> usize` (`(knob_count() + 2) / 3`), `EffectKind::knobs(self) -> [&'static str; 6]`, `EffectKind::launch(self) -> [f32; 6]`.

- [ ] **Step 1: Widen the catalogue** — `knobs()`/`launch()` return six-wide; each existing entry appends `""`/`0.0`; add `knob_count()` and `pages()`; update `the_finished_catalogue_is_pinned_in_order` (each existing kind's `knobs()` is its three captions plus `""` × 3).
- [ ] **Step 2: Widen the slot and save** — `FX_KNOBS = MAX_KNOBS`, `EffectSlot::new` reads `launch()` (now six), `SavedSlot.knobs: [f32; 6]`, `saved_slot`/`apply_slot` write/read six, `SAVE_VERSION = 40`.
- [ ] **Step 3: Fix the clamps** — `midi/performance.rs` `EffectKnob` resolves `min(FX_KNOBS - 1)`; confirm `automation.rs` guards and the `[Option<f32>; FX_KNOBS]` array follow `FX_KNOBS`.
- [ ] **Step 4: Read six in the mixer** — `Engine::set` builds `knobs: [slot.knob(0)..slot.knob(5)]` (replacing the padding).
- [ ] **Step 5: Add the two-page face** — `draw_plain_row`/`draw_midi_row` draw the current page's three captions into `rects.knobs[0..3]`, binding to slot knobs `page*3 + i`; a `1·2` key in a spare rect toggles the page for kinds with `pages() > 1`; page resets to 1 on kind change; three-knob kinds show no page key and behave exactly as before.
- [ ] **Step 6: Fix the save-file pins** — run `cargo test -p acid-app --test persist`; update `tests/persist.rs`'s expected bytes to the 6-knob `SavedSlot` and version 40 (the pin test is the authority on the new shape).
- [ ] **Step 7: Run the gates** — `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 8: Commit** — "a six-knob effect slot and a two-page face (SAVE_VERSION 40)".

## Task 4: `AMP` lands — catalogue entry, mixer engine, face row, acceptance test

**Files:**
- Modify: `rust/crates/acid-app/src/effects.rs` (add the `Amp` catalogue entry at index 11; `midi_setting` arm `EffectKind::Amp => None`)
- Modify: `rust/crates/acid-app/src/state.rs` (`play_routing` arm `EffectKind::Amp => self.routing()`)
- Modify: `rust/crates/acid-app/src/audio/mixer.rs` (`Engine::Amp` + every match arm + `build_engine`)
- Modify: `rust/crates/acid-app/src/ui/mixer_panel.rs` (`draw_slot_row`: `EffectKind::Amp` joins the plain-knob group)
- Modify: `rust/crates/acid-app/tests/mixer_live.rs` (or the effects live test — drive the amp face through real frames)
- Modify: `rust/crates/acid-app/src/effects.rs` pin test (`ALL` order, `Amp` knobs/launch/index)

**Interfaces:**
- Consumes: `acid_core::effects::amp::Amp` (Task 2), `EffectKind::knob_count`/`pages` (Task 3).
- Produces: `EffectKind::Amp` (index 11), `Engine::Amp(Amp)`.

- [ ] **Step 1: Write the acceptance test** — (a) `EffectKind::Amp` appears exactly once in `ALL` and is last; (b) `Amp` satisfies `Effect` (compile-time); (c) a live frame test: pick `AMP` into a slot and the face shows `GAIN`/`BASS`/`MID`, the `1·2` key flips to `TREBLE`/`PRESENCE`/`MASTER`, and each caption routes to the right slot knob (0–5).
- [ ] **Step 2: Run to verify it fails** — `cargo test -p acid-app` (no `EffectKind::Amp` yet).
- [ ] **Step 3: Add the catalogue entry** — `Amp => { label: "AMP", knobs: ["GAIN","BASS","MID","TREBLE","PRESENCE","MASTER"], switches: [None, None], launch: [0.35, 0.5, 0.5, 0.5, 0.5, 0.7], says: "A guitar amp: GAIN into the drive, BASS/MID/TREBLE the tone, PRESENCE the speaker's top, MASTER the output level.", is_midi: false, resets_knobs: true, routable: true }`; `midi_setting` arm returns `None`; `play_routing` arm returns `self.routing()`.
- [ ] **Step 4: Wire the mixer engine** — `Engine::Amp(Amp)`, the `kind`/`is_delay`/`set`/`process`/`is_silent`/`clear`/`take_line` arms, and `build_engine` (`EffectKind::Amp => Some(Engine::Amp(Amp::new(sample_rate)))`).
- [ ] **Step 5: Add the face row** — `EffectKind::Amp` to the `Chorus|Drive|Phaser|Crush|Pump` group in `draw_slot_row`, so `draw_plain_row` draws it (two pages) with the `1·2` key.
- [ ] **Step 6: Run the gates** — `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- [ ] **Step 7: Commit** — "the AMP effect: drive → tone → cab over two pages".

## Task 5: The guide — `25-the-effects.md`, the fact list, a screenshot

**Files:**
- Modify: `docs/guide/src/25-the-effects.md` (twelve kinds, not eleven; the "every kind is three knobs" claim gains the AMP two-page exception; add the `AMP` row to the table and an `### AMP` section; edit the picker/knobs-stay prose for `AMP` resetting like `PUMP`)
- Modify: `docs/guide/check.sh` (pin the new facts: `AMP` has six knobs over two pages, its captions are `GAIN` `BASS` `MID` `TREBLE` `PRESENCE` `MASTER`)
- Modify: `docs/guide/src/img/README.md` + a new `img/` screenshot (if a picture of the amp face is added, record the state and the command)

**Interfaces:**
- Consumes: the face and captions from Tasks 3–4 (the panel as it now runs).

- [ ] **Step 1: Edit `25-the-effects.md`** — the intro's "one of eleven kinds" → "twelve"; the "every kind is three knobs and an `ON`" sentence notes the `AMP` two-page exception; add the `AMP` row to the kinds table and an `### AMP` section with the six knobs and the `1·2` key.
- [ ] **Step 2: Pin the facts** — add `AMP`'s six-knob / six-caption claims to `check.sh`'s fact list.
- [ ] **Step 3: Retake or add a screenshot** — only if it earns its place (the amp face's `1·2` key is new); follow `docs/guide/src/img/README.md` for the state + command, and the AGENTS.md screenshot recipe (fresh `TAKKA_ACID_DATA_DIR`, 2× Xvfb at 2000×1400, verify geometry, kill the app and Xvfb after).
- [ ] **Step 4: Run the book check** — `./docs/guide/check.sh` green.
- [ ] **Step 5: Commit** — "guide: the AMP effect over two pages".

---

## Progress

- **Task 1 (Cab atom):** Added `acid-core::cab::Cab` — a 64-tap fixed windowed speaker impulse (decaying 400 Hz resonance, raised-cosine faded, zero-mean, normalised so |H| = 1 at 1 kHz) plus a fixed 5.5 kHz RBJ lowpass and a `PRESENCE`-driven 3 kHz high shelf (±6 dB), then a plain `MASTER` gain, mono in-place like `Eq`. Proved by `tests/cab.rs` (6 tests): `FIR_LEN == 64`, a constant input settles to < 1e-3, centred presence passes 1 kHz at 0 dB (well within ±3 dB), `MASTER` 0 and off are exact silence, and `is_silent` is true fresh/off and false when fed. Ruling: the impulse is normalised at a named `PASSBAND_HZ = 1 kHz` (the "mid frequency" the design's ~unity passband and the test's ±3 dB both refer to) rather than at its resonance peak, so the mid-frequency unity is exact by construction; the cost if wrong is a mild low-mid bump at the 400 Hz resonance (a cab-shaped colour, corrected by the tone stack if ever unwanted). Also ruling: `pub struct Cab` has private fields (a unit struct cannot hold the FIR/history), which the plan's `pub struct Cab;` shorthand intended.

- **Task 2 (Amp composite + six-knob `EffectParams`):** Widened `EffectParams.knobs` to `[f32; MAX_KNOBS]` with `pub const MAX_KNOBS: usize = 6` in `effect.rs`; the eight existing effects keep reading `p.knobs[0..3]` and behave identically. Added `acid-core::effects::amp::Amp { drive: Shaper, tone: Eq, cab: Cab }`, composed by value: `set(on, gain, bass, mid, treble, presence, master)` pins `drive.set(on, gain, 1.0, 0.0)`, `tone.set(on, [bass, mid, treble])`, `cab.set(on, presence, master)`; `process` chains drive → Eq(in place on `out_l`) → Cab(in place on `out_l`) → `out_r.copy_from_slice(out_l)`; `is_silent` is `drive.is_silent() && cab.is_silent()` (the `Eq` is a wire, no tail of its own); `clear` clears all three; nothing allocates in `process`. `impl Effect for Amp` delegates to the inherent methods (the `Shaper` pattern) and reads `p.knobs[0..6]`. Padded the eight `Engine::set` `knobs:` literals in `mixer.rs` to six-wide with trailing `0.0` — the only acid-app change, to keep it compiling against the wider params (the slot stays 3-wide until Task 3). Proved by `tests/amp.rs` (7 tests): a compile-time `assert_effect::<Amp>()` bound, a hot sine clips (3rd harmonic of a driven pass ≫ a clean pass), the cab rolls the top off (9 kHz energy ≪ a bare drive's), `MASTER` 0 and off are exact silence, `is_silent`/`clear` behave, and the trait's `set` reads the six knobs in order. Ruling: `#[allow(clippy::too_many_arguments)]` on the inherent `set` — its 8 args are the plan's contract (six knobs + `on`), matching the repo's existing allow on the mixer's `Engine::set` and the FM machines. Ruling: `Amp` is reached as `acid_core::effects::amp::Amp` (not re-exported at the crate root, which the plan does not call for until the catalogue entry in Task 4).

- **Task 3 (six knobs everywhere):** `FX_KNOBS = acid_core::effect::MAX_KNOBS` (6); `EffectSlot.knobs` and `SavedSlot.knobs` are six-wide; `SAVE_VERSION` 39 → 40; the catalogue's `knobs()`/`launch()` return `[&str; 6]`/`[f32; 6]` (all eleven kinds append `""`/`0.0`) with new `knob_count()`/`pages()`; the mixer's `Engine::set` reads `slot.knob(0..6)`; `midi/performance.rs` `EffectKnob` clamps to `FX_KNOBS - 1`; and the face gained a general two-page capability — a `1·2` key in a spare rect for kinds with `pages() > 1`, a per-instance `EffectPage` in `PanelState` (a `BTreeMap<EffectPageKey, EffectPage>` keyed by device+slot, reset to page 1 on kind change), and a `MixEffectPage` tip. Proved by the full `cargo test --workspace` (persist, automation, clip_automation, mixer_live, rack_recall, performance all green), plus `tests/persist.rs` pinning `SAVE_VERSION` 40 and a new `a_three_knob_slot_document_pads_to_six` that rewrites a v39 document's three-element knobs array and asserts it loads to `[a, b, c, 0, 0, 0]`. Ruling (beyond the plan, and the right call): `SavedSlot.knobs` carries `#[serde(deserialize_with = "deserialize_six_knobs")]` — a lenient reader that pads a shorter array with `0.0` and cuts a longer one to six — because a version-39 document must still load, and padding is the file's own meaning (the three inert knobs launch at `0.0` on every kind that existed then). Ruling: the child also fixed a second `.min(2)` the plan missed, in `persist.rs`'s `live_target` (`SavedTarget::EffectKnob` → `PerformanceTarget::EffectKnob`), so saved performance maps keep knob indices 3–5.

- **Task 4 (AMP lands):** Added `EffectKind::Amp` at index 11 (appended last, so no existing kind's stored number moves; `EffectKind::ALL` grows 11 → 12) — `label: "AMP"`, six captions `GAIN`/`BASS`/`MID`/`TREBLE`/`PRESENCE`/`MASTER`, `switches: [None, None]`, `launch: [0.35, 0.5, 0.5, 0.5, 0.5, 0.7]`, `is_midi: false`, `resets_knobs: true` (picking `AMP` lands all six at launch so `MASTER` is 0.7, never silent), `routable: true`; `midi_setting` returns `None` (audio), `snap_knob` returns `value` (all six are raw positions). Wired `play_routing` (`EffectKind::Amp => self.routing()`), the `persist::sanitize_slot` arm (no narrowing — six plain 0…1 positions), the mixer `Engine::Amp(Amp)` plus its `kind`/`is_delay`/`set`/`process`/`is_silent`/`clear`/`take_line` arms and `build_engine` (`Some(Engine::Amp(Amp::new(sample_rate)))`, imported `acid_core::effects::amp::Amp`), and `draw_slot_row`'s plain-knob group (`Chorus | Drive | Phaser | Crush | Pump | Amp`) so `draw_plain_row` draws the two-page face built in Task 3. Proved by the pin test (`ALL` ends `.., Arpeggiator, Amp`; `Amp.index() == 11`; knobs/launch/index/knob_count==6/pages==2/says-contains-all-six; and `the_saved_effect_numbers_do_not_move` now ends `(K::Amp, 11)`), the new live test `the_amp_row_shows_six_knobs_over_two_pages_and_routes_them` (fresh pick lands all six at launch; page 1 shows `GAIN`/`BASS`/`MID`, the `1·2` key flips to `TREBLE`/`PRESENCE`/`MASTER`, and each page's three cells write the right slot knobs 0–5), and the two picker count tests moved to twelve kinds (nine audio). Ruling (the plan did not say, and the right call): `#[allow(clippy::large_enum_variant)]` on the mixer's `Engine` — the amp's `Cab` holds its 64-tap FIR + history + biquads inline (872 bytes, the largest variant), exactly the `midi_fx::Processor` precedent, so the audio thread never allocates to switch a slot; the enum is built once on the allocating path and only borrowed in the render loop. Also ruling: the live test reads captions off the slot's own row (`painted_text_rects` filtered to `row.cell`), not the whole band, because `MID` is also the EQ column's word and `MASTER` also the master fader's.

- **Task 5 (guide text + facts; the screenshot is a separate task):** `25-the-effects.md` now says twelve kinds with the `AMP` exception on the "three knobs" claim, names `PUMP` **and** `AMP` as the two kinds that reset on pick, retitles the table "The twelve kinds" with an `AMP` row, and adds an `### AMP` section (drive → tone → cab, the first composite effect; six knobs over two pages with the `1·2` page-view key). Corrected the page's "three positions" and "`KNOB 1..3` turn the three knobs" to the six-knob slot. `check.sh` pins `six knobs over two pages` and the captions `GAIN`/`BASS`/`TREBLE`/`PRESENCE` (`MID` and `MASTER` were already pinned), and `'the eleven kinds one by one'` → `'the twelve kinds one by one'`. Also fixed the same stale counts where they cross-referenced the band: `24-the-mixer.md` (list of twelve, the `AMP` six-knob exception, "PUMP and AMP reset", "twelve kinds one by one"), `20-reference.md` (nine audio kinds, six learnable knobs) and `29-performance-templates.md` (`KNOB 1..6` on a slot, `KNOB 1..3` on an EQ). `./docs/guide/check.sh` green. The screenshot (Step 3) is deferred, so `img/README.md` and `effect-picker.png` stay as they are.

- **Task 5 (screenshots, follow-on):** retook `img/effect-picker.png` showing all twelve kinds (the eleven plus `AMP`), and added `img/amp-face.png` (page 1: `GAIN` `BASS` `MID` with the `1·2` key) and `img/amp-face-page2.png` (page 2: `TREBLE` `PRESENCE` `MASTER`). Session: fresh `Xvfb :192` (`getdisplaygeometry` `2000 1400`, window `1960x1340`), empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-41-shot`, `WINIT_X11_SCALE_FACTOR=2` software GL; `MIX` at 1828,1126, `TRACK` slot 1 heading at 130,840, the picker's `AMP` row at 980,1162, the `1·2` key at 78,874, pointer parked at 1990,1390 before every grab. Rects from a throwaway `examples/print_rects.rs` (deleted afterwards). `amp-face.png` and `amp-face-page2.png` are referenced from `25-the-effects.md`'s `### AMP` section; all three pictures and the session note are recorded in `img/README.md`. `./docs/guide/check.sh` green.

- **Branch review (post-tasks, fresh `reviewer` subagent on `phase-41-amp-sim` vs `origin/main`):** verdict "needs fixes" with four findings, all acted on in commit `c2a6c62` and re-gated green. (1) **must-fix** — `state::set_kind`'s reset guard `kind.resets_knobs() && !previous.resets_knobs()` broke the `PUMP`↔`AMP` hop: both kinds reset, so neither ever did, and a fresh `AMP` picked over `PUMP` inherited `MASTER = 0` (silence). Fixed to `kind.resets_knobs() && previous != kind` (a generic identity check, not a per-variant decision), and pinned by a new `picking_amp_after_pump_resets_and_pump_after_amp_resets` test covering `PUMP`→`AMP`, re-pick, and `AMP`→`PUMP`. (2) **should-fix** — the face page key painted `1·2` (U+00B7), outside the "ASCII only, `…` is the one exception" rule; changed to `1/2` across the face caption, the guide, `img/README.md`, and the doc/test comments. (3) **note** — `25-the-effects.md`'s "nothing is hidden behind a page" contradicted the AMP two-page face; qualified to "except an `AMP`'s second page". (4) **note** — two stale doc comments ("except `PUMP`" in `set_kind`, "resets its three positions" in `resets_knobs`); both now name `PUMP` and `AMP` and the six positions. The reviewer confirmed the extra files Task 3 touched (`ui/mod.rs` page state, `ui/tips.rs` page-key tip, the second `.min(2)` in `persist::live_target`, `deserialize_six_knobs`) were in-scope completion, not creep, and found no `_` arm, no `==` on a catalogue enum, no hand-kept second list, no allocation on the render path, and no stale `egui::Id`.
