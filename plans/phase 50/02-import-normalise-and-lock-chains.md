# Import Normalise and Lock Chains Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at
> the end of every task.

**Goal:** Add a `STD`/`MAX` normalise choice to the three sample-driven devices' import doors, and turn the keyboard and
automation locks into shift-clickable chains so several devices receive keyboard notes or focused automation.

**Architecture:** A new `acid_app::normalise` module owns the ceiling and both mode algorithms (peak scale, RMS target plus
an offline lookahead limiter). Both import paths call it, and the sample browser carries the chosen mode through `main`'s
doors. `PerformanceState` moves its two lock targets from `AtomicUsize` to `ArcSwap<Vec<usize>>` chains using the existing
`chain_after_click` rule; the router, performance-map application and computer keyboard fan out to every locked device.

**Tech Stack:** Rust workspace (`acid-app`), egui/eframe live panel tests, mdBook guide, existing WAV/decoder/sample
browser.

**Spec:** `docs/superpowers/specs/2026-12-25-import-normalise-and-lock-chains-design.md`

## Global Constraints

- Device captions and catalogs stay: three sample devices (`SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`); `SAVE_VERSION` stays
  **46**; no `SavedState`/`SavedDevice` field or order change.
- The two normalise modes are exactly: `Standard` (`STD`, default, peak-normalise to `0.89`) and `Max` (`MAX`,
  peak-normalise to `0.89`, then if RMS `< 0.25` scale to RMS `0.25` and run the lookahead limiter with ceiling `0.89`).
  Every sample in `MAX` output must satisfy `|x| <= 0.89`.
- The normalise scope is the samplers' kept ten-second slice (`patch_library::shape`), and the RE-PLAYER's whole decoded
  file (`persist::import_sound`). Existing `import_sample`/`add_zone`/`draft_stage_zone`/`import_sound` signatures keep
  their `Standard` behaviour; `_with` variants take the mode.
- The sample browser shows the normalise key only for `SampleDoor::{SamplerImport, DraftZone, RePlayer}`; `SampleDoor::
  Vocoder` is unchanged and keeps its layout. The caption is `NORM: STD` or `NORM: MAX`, the `egui::Id` is
  `sample-browser-normalise`, the choice resets to `STD` when the browser opens, and `close` keeps it for `main` to read.
- Lock click rule is phase 49's `device::chain_after_click`: normal click clears when the clicked device is the sole chain
  member, else isolates `{clicked}`; Shift-click clears the whole chain when clicked is in it, else appends it. MIDI lock
  presses are normal clicks (`chain: false`). Learn mode ignores Shift and only picks.
- Several keyboard-locked devices receive controller notes (role `PlayAndControl` still gates; port/channel filters are
  bypassed) and computer-keyboard notes; several automation-locked devices receive `FOCUSED` device-scoped mappings and
  focused track-effect mappings. Explicit `DEV n` targets, rack/global targets and selection actions stay as they are.
- No step/roll editing with a multi-device keyboard chain: a chain other than just the selected device auditions on every
  locked pitched device (drum targets ignore keys) and writes nothing; held keys are released on every device they went to
  before the route or selection changes.
- Locks stay live performance state, not saved. No lock/allocation is added to the audio callback (the audio callback does
  not read `PerformanceState`). No `_` arms or `==` on catalogue enums; no font glyphs; existing `egui::Id`s unchanged.
- Gates at the end of every Rust task: `cd rust && cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`. Run `./docs/guide/check.sh` when the guide
  moves. Kill any `takka-acid`/`Xvfb` launched:
  `pkill -x takka-acid 2>/dev/null || true; pgrep -x takka-acid || true` (must print nothing).

## Review Focus

- **MAX limiter safety:** a one-sample file, an odd-length file, a very short rate, a silent/zero-peak file, a file with a
  single full-scale transient and long quiet body, and a file already at or above the RMS target: all finite, none
  exceeding `0.89`, no panic, `STD` unchanged. The short-window average around each peak must stay under the peak's
  needed gain, so the ceiling is never exceeded.
- **Scope boundary:** sampler imports normalise only the first ten seconds they keep (a loud tail past ten seconds does not
  change the kept slice's gain); RE-PLAYER imports normalise across the whole file (a quiet 12-second file with a loud
  ending is lifted across its length). Both write the same bytes they return.
- **Door plumbing and reset:** toggling the key on one door, importing, and reopening another door starts at `STD`;
  `close` keeps the mode for `main`; vocoder door never shows the key and its label/footer geometry is unchanged.
- **Chain transitions:** every normal/Shift sequence on both locks; a multi chain survives rack reorder by device number;
  removing one member leaves the rest; replacing the rack/song clears both; learned lock presses isolate then clear.
- **Fan-out boundaries:** two automation locks receive a focused device knob/CC and a focused track-effect control while a
  third selected device is untouched; an explicit `DEV n` mapping still hits only `n`; a keyboard chain routes notes to
  every locked playing device, skips a `ControlOnly` or missing one, and never falls back to focus/filters; a multi chain
  including the selected device auditions without editing its face.
- **Held-key lifecycle:** keys held across a keyboard-chain change, selection change, window focus loss, or drum-only
  target are released on every device they were pressed on, including a two-device chain.

---

## Files and Interfaces

- Create: `rust/crates/acid-app/src/normalise.rs` — `Normalise`, `CEILING`, `MAX_RMS`, `apply`.
- Modify: `rust/crates/acid-app/src/lib.rs` — `pub mod normalise;`.
- Modify: `rust/crates/acid-app/src/patch_library.rs` — `_with` import functions, `shape` takes the mode, `PEAK` alias of
  `normalise::CEILING`.
- Modify: `rust/crates/acid-app/src/persist.rs` — `import_sound_with`, existing `import_sound` delegates, `SOUND_PEAK`
  alias of `normalise::CEILING`.
- Modify: `rust/crates/acid-app/src/ui/mod.rs` — `SampleDoor::offers_normalise`, `open_sampler_import`/`open_draft_zone`/
  `open_replayer_sample` unchanged door values, `keyboard_route`/multi-target computer keyboard, `HeldKey::devices`.
  Task 3 makes the temporary single-target adapter from the removed `keyboard_lock()` getter; Task 5 replaces it.
- Modify: `rust/crates/acid-app/src/ui/sample_browser.rs` — `Browser::normalise`, `Rows::normalise`, key draw/toggle.
- Modify: `rust/crates/acid-app/src/ui/replayer_panel.rs` — `land_replayer_sample(..., normalise, data_dir)`.
- Modify: `rust/crates/acid-app/src/main.rs` — `apply_sample_door` mode plumbing, `import_sample_from` /
  `stage_draft_zone_from` / `land_replayer_sample` parameters, request drain, `fill_mirrors` lock chain checks.
- Modify: `rust/crates/acid-app/src/midi/performance.rs` — `ArcSwap<Vec<usize>>` lock chains and helpers,
  `resolve_devices`, `resolve_effects`, fan-out application, lock-target chain presses.
- Modify: `rust/crates/acid-app/src/midi/route.rs` — keyboard chain note routing.
- Modify: `rust/crates/acid-app/src/device.rs` — `click_keyboard_lock`/`click_automation_lock`, remove/replace chain
  maintenance, `Request::ClickKeyboardLock`/`ClickAutomationLock`.
- Modify: `rust/crates/acid-app/src/ui/strip.rs`, `ui/mixer_panel.rs`, `ui/face.rs` — Shift-click requests, chain mirrors,
  keyboard route face dispatch.
- Modify: `rust/crates/acid-app/src/ui/tips.rs` — four lock tips (the sample browser has no hover tips today, so the
  normalise key gets none).
- Modify guide: `docs/guide/src/14-midi.md`, `15-keyboard.md`, `18-a-rack-of-devices.md`, `24-the-mixer.md`,
  `26-the-sampler.md`, `27-the-poly-sampler.md`, `33-the-vocoder.md`, `35-the-re-player.md`, `20-reference.md`,
  `docs/guide/check.sh`.

Interfaces later tasks rely on:

```rust
// acid-app/src/normalise.rs
pub enum Normalise { Standard, Max }
impl Normalise {
    pub const ALL: [Normalise; 2];
    pub fn index(self) -> usize;
    pub fn label(self) -> &'static str; // "STD" | "MAX"
    pub fn next(self) -> Self;
}
pub const CEILING: f32 = 0.89;
pub const MAX_RMS: f32 = 0.25;
pub fn apply(samples: &mut [f32], rate: f32, mode: Normalise) -> bool;

// acid-app/src/patch_library.rs
pub fn import_sample_with(from: &Path, dir: &Path, rate: f32, launch: Tone, normalise: Normalise)
    -> Result<ImportedPatch, ImportError>;
pub fn add_zone_with(from: &Path, dir: &Path, name: &str, rate: f32, normalise: Normalise)
    -> Result<ImportedPatch, ImportError>;
pub fn draft_stage_zone_with(draft: &mut PatchDraft, from: &Path, rate: f32, normalise: Normalise)
    -> Result<ImportedPatch, ImportError>;

// acid-app/src/persist.rs
pub fn import_sound_with(source: &Path, wanted: &str, rate: f32, data_dir: &Path, normalise: Normalise)
    -> Result<(String, Arc<[f32]>), SoundError>;

// acid-app/src/ui/sample_browser.rs
pub struct Browser { pub normalise: Normalise, /* ...existing fields... */ }
pub struct Rows { pub normalise: Rect, /* ...existing fields... */ }

// acid-app/src/ui/mod.rs
impl SampleDoor {
    pub fn offers_normalise(&self) -> bool;
}

// acid-app/src/ui/replayer_panel.rs
pub fn land_replayer_sample(
    panel: &mut PanelState,
    shared: &SharedState,
    path: &Path,
    rate: f32,
    normalise: Normalise,
    data_dir: &Path,
) -> Result<String, crate::persist::SoundError>;

// acid-app/src/midi/performance.rs
impl PerformanceState {
    pub fn keyboard_locks(&self) -> Arc<Vec<usize>>;
    pub fn set_keyboard_locks(&self, numbers: Vec<usize>);
    pub fn keyboard_locked(&self, number: usize) -> bool;
    pub fn automation_locks(&self) -> Arc<Vec<usize>>;
    pub fn set_automation_locks(&self, numbers: Vec<usize>);
    pub fn automation_locked(&self, number: usize) -> bool;
    pub fn automation_device(&self) -> usize; // first lock, else focus_device()
}
pub fn resolve_devices<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    scope: DeviceScope,
) -> Vec<&'a SharedState>;
pub fn resolve_effects<'a>(
    state: &PerformanceState,
    bus: &'a BusState,
    focus: EffectFocus,
) -> Vec<ResolvedEffect<'a>>;

// acid-app/src/device.rs
pub enum Request {
    ClickKeyboardLock { index: usize, chain: bool },
    ClickAutomationLock { index: usize, chain: bool },
    // ...existing variants...
}
impl Rack {
    pub fn click_keyboard_lock(&mut self, index: usize, shift: bool);
    pub fn click_automation_lock(&mut self, index: usize, shift: bool);
}
```

---

### Task 1: The normalise module and both import paths

**Files:**
- Create: `rust/crates/acid-app/src/normalise.rs`
- Modify: `rust/crates/acid-app/src/lib.rs`
- Modify: `rust/crates/acid-app/src/patch_library.rs`
- Modify: `rust/crates/acid-app/src/persist.rs`
- Test: `rust/crates/acid-app/src/normalise.rs` (inline unit tests), `tests/patch_library.rs`, `tests/persist.rs`,
  `tests/sampler_live.rs` if needed for existing call signatures

**Interfaces:**
- Consumes: existing `wav::encode`, `decoder::decode_any`/`decode_any_full`, `patch_library::shape`,
  `persist::{numbered_name, sound_path, write_atomic}`.
- Produces: the `Normalise`, `normalise::{apply, CEILING, MAX_RMS}` and `_with` import interfaces above.

- [ ] **Step 1: Write failing normalise and import tests.**

  In `normalise.rs` inline tests (or `#[cfg(test)] mod tests`):
  - `standard_peak_normalises_to_the_ceiling`: a sine/impulse slice peaks within `1e-6` of `CEILING`.
  - `max_lifts_a_quiet_high_crest_signal_and_never_exceeds_the_ceiling`: build e.g. 48 kHz 1 s with many low-amplitude
    samples and a few high peaks (crest > 20 dB), run `STD` and `MAX` copies; assert `MAX` RMS is at least 2 dB above
    `STD` (and above `STD` + small margin), `MAX` peak `<= CEILING`, both finite, and `STD` output unchanged.
  - `max_leaves_an_already_loud_signal_at_the_standard_result`: a full-scale sine or dense signal whose peak-normalised
    RMS is `>= MAX_RMS`; `MAX` equals `STD` exactly.
  - `silence_empty_and_non_finite_inputs_are_refused`: `&mut []`, all zeros, and a slice containing `f32::NAN`/`INFINITY`
    return false and leave samples untouched; a one-sample input and an odd length do not panic.
  - `the_limiter_keeps_a_single_spike_under_the_ceiling`: an impulse plus a quiet constant body; every output sample
    `<= CEILING` and the body is louder than `STD`.

  In `tests/patch_library.rs`:
  - `import_sample_with_max_lifts_a_quiet_ten_second_slice`: import a quiet 12 s file with a loud tail past 10 s through
    `import_sample_with(..., Normalise::Max)` and `Normalise::Standard` into two patch dirs; assert both kept samples are
    the ten-second length, both peaks `<= normalise::CEILING`, `Max` RMS is louder than `Standard` RMS, and the stored WAV
    decodes to the same samples as the compiled patch zone.
  - `draft_stage_zone_with_carries_the_normalise_mode`: staging a quiet file into draft with `Max` yields the louder
    normalized zone and writes its staged WAV; `add_zone_with` similarly accepts both modes.

  In `tests/persist.rs`:
  - `import_sound_with_max_lifts_a_quiet_whole_twelve_second_file`: write a quiet 12 s WAV (longer than the sampler cap)
    through `import_sound_with(..., Normalise::Max, ...)` and `Standard`; assert both returned and stored lengths are 12 s,
    peaks `<= normalise::CEILING`, `Max` RMS is louder, and the stored WAV matches the returned samples. Keep the existing
    `import_sound` tests passing unchanged (delegates to Standard).

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --lib normalise --test patch_library --test persist` — expected FAIL/not compile
  (`normalise` module and `_with` functions missing).

- [ ] **Step 3: Implement `normalise.rs` and wire both import paths.**

  Add `pub mod normalise;` to `lib.rs`. Implement `Normalise` with `ALL`, derived `index`, `label`, `next`, `CEILING = 0.89`,
  `MAX_RMS = 0.25`, and `apply`:
  - Standard: finite/positive peak check then scale to `CEILING`.
  - Max: apply Standard; compute RMS; if RMS finite and below `MAX_RMS`, scale by `MAX_RMS / rms`; build `desired`, sliding
    minimum via `VecDeque`, sliding average, multiply and clamp to `CEILING`. Use `rate.max(1.0)` for the 5 ms radius.
  In `patch_library.rs`, make `const PEAK: f32 = crate::normalise::CEILING;` (or replace uses with `normalise::CEILING`),
  thread `normalise: Normalise` through `shape`, `land_one`, `land_into`, add `_with` variants for `import_sample`,
  `add_zone`, `draft_stage_zone`, and have existing functions call `_with(..., Normalise::Standard)`. `shape` calls
  `normalise::apply(&mut whole, rate, normalise)` and returns `None` when it returns false. In `persist.rs`, set
  `pub const SOUND_PEAK: f32 = crate::normalise::CEILING;`, add `import_sound_with` using `normalise::apply` on the whole
  decoded `Vec<f32>` (false -> `SoundError::Empty`), and make `import_sound` call it with `Normalise::Standard`.

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "normalise: standard and MAX level on every sample import"`

---

### Task 2: The sample browser normalise key and door plumbing

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/sample_browser.rs`
- Modify: `rust/crates/acid-app/src/ui/replayer_panel.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Test: `rust/crates/acid-app/tests/sample_browser_live.rs`, `tests/replayer_live.rs`, `tests/sampler_live.rs`

**Interfaces:**
- Consumes: Task 1's `_with` functions and `Normalise`; existing `SampleDoor`, `sample_browser::Browser/Rows/draw`,
  `replayer_panel::land_replayer_sample`.
- Produces: `SampleDoor::offers_normalise`, `Browser::normalise`, `Rows::normalise`, `land_replayer_sample(...,
  normalise, data_dir)`, and `main`'s door mode plumbing.

- [ ] **Step 1: Write failing live tests.**

  In `tests/sample_browser_live.rs`:
  - `the_normalise_key_shows_and_toggles_for_sample_doors`: open `ui::open_sampler_import` (and the RePlayer
    door via `ui::open_replayer_sample`); find `rows = sample_browser::rows(...)`; click `rows.normalise.center()` through the
    frame harness and assert `panel.sample_browser.normalise` moves `STD -> MAX -> STD` (and the key's painted text reads
    `NORM: STD`/`NORM: MAX`).
  - `the_vocoder_door_has_no_normalise_key_and_keeps_its_footer`: open `open_vocoder_mod` with `ModSource::Sample`; assert
    no painted `NORM:` text and that clicking the `rows.normalise` area changes nothing; `SELECTED` label still starts
    beside `LOAD`.
  - `the_normalise_choice_resets_when_the_browser_opens`: toggle to `MAX`, close (the choice survives `close`), then call
    `ui::open_replayer_sample` again; assert `Standard` at open.

  In `tests/replayer_live.rs`:
  - `land_replayer_sample_with_max_stores_a_louder_sample_under_the_ceiling`: import the same quiet 12 s WAV with
    `Normalise::Standard` and `Normalise::Max` into fresh data dirs through `land_replayer_sample`; assert `Max` state
    sample RMS is louder, peak `<= normalise::CEILING`, duration is 12 s, and the stored `sounds/<name>.wav` matches.

  In `tests/sampler_live.rs`:
  - assert a sampler door opened by `NEW PATCH FROM A SAMPLE` has `panel.sample_browser.normalise` read by the load path
    (a live handler test if the harness exposes the door cycle; otherwise pin `SampleDoor::offers_normalise` and Task 1's
    `import_sample_with` are covered). At minimum pin `SampleDoor::SamplerImport.offers_normalise()` and
    `SampleDoor::DraftZone.offers_normalise()` in a unit/live assertion.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --test sample_browser_live --test replayer_live --test sampler_live` — expected FAIL
  (missing field/key/signature).

- [ ] **Step 3: Implement the browser key and plumbing.**

  - `normalise` in `sample_browser`: add `pub normalise: Normalise` to `Browser` (default via `Normalise::default()`); keep
    it in `close` and reset to default in `open`. Add `const NORMALISE_WIDTH: f32 = 116.0;`. In `rows`, place
    `normalise` next to `load` (`load.right() + CARD_PADDING * s`, width `NORMALISE_WIDTH * s`, same height/row),
    keeping `cancel` at the right wall.
  - In `SampleDoor` impl (ui/mod.rs), add `pub fn offers_normalise(&self) -> bool` with a written-out match: `Vocoder(_)`
    false, `SamplerImport`/`DraftZone`/`RePlayer(_)` true.
  - In `draw`: determine `offered = state.sample_door.as_ref().is_some_and(SampleDoor::offers_normalise)`. If offered, draw
    `transport::card_button_at_font` with id `sample-browser-normalise`, label `format!("NORM: {}", normalise.label())`,
    lit when `matches!(normalise, Normalise::Max)`, and on click set `state.sample_browser.normalise = normalise.next()`.
    Paint the label room from `if offered { rows.normalise.right() } else { rows.load.right() }` to `rows.cancel.left()`,
    preserving the vocoder footer. The browser's controls carry no hover tips today; do not add one for this key.
  - `replayer_panel::land_replayer_sample`: add `normalise: Normalise` before `data_dir` and call
    `import_sound_with(path, &wanted, rate, data_dir, normalise)`.
  - `main.rs`: in `apply_sample_door`, read `let normalise = self.panel.sample_browser.normalise;` before matching and pass
    it to `import_sample_from(path, normalise)` -> `import_sample_with`, `stage_draft_zone_from(path, normalise)` ->
    `draft_stage_zone_with`, `land_replayer_sample(number, path, normalise)` -> `replayer_panel::land_replayer_sample(...,
    normalise, &data)`. Update existing replayer_live calls with `Normalise::Standard` where they exercise the old path.

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "sample: choose STD or MAX normalise in the browser"`

---

### Task 3: Lock chains in state, rack, requests and strip/mixer keys

**Files:**
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/device.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/ui/strip.rs`, `ui/mixer_panel.rs`, `ui/mod.rs` (temporary `keyboard_locks().first()`
  adapter in `keyboard_target`, replaced in Task 5)
- Modify: `rust/crates/acid-app/src/midi/route.rs` (temporary `keyboard_locks().first()` adapter in the note branch,
  replaced by the chain loop in Task 4)
- Test: `rust/crates/acid-app/src/device.rs` unit tests, `tests/mixer_live.rs`, `tests/devices_live.rs`,
  `tests/performance.rs`, `tests/keys_live.rs`, `midi/route.rs` inline tests (compile-level setter/getter updates in this
  task; fan-out/keyboard tests are Tasks 4 and 5)

**Interfaces:**
- Consumes: existing `device::chain_after_click`, `PerformanceState`, `Rack`, `Request`, strip/mixer key geometry and
  mirrors.
- Produces: the `PerformanceState` lock-chain getters/setters, `Rack::{click_keyboard_lock, click_automation_lock}`,
  `Request::{ClickKeyboardLock, ClickAutomationLock}`, and chain mirrors.

- [ ] **Step 1: Write failing chain-model and live-click tests.**

  In `tests/performance.rs` and `device.rs` unit tests:
  - `keyboard_and_automation_lock_chains_follow_the_click_rule`: a three-device rack; normal/shift
    `rack.click_keyboard_lock` and `rack.click_automation_lock` sequences produce the exact `chain_after_click` results
    for both chains (`keyboard_locks()` / `automation_locks()` compare as `Vec<usize>` via `*`), and a normal click on two
    sequentially isolates then clears.
  - `removing_one_locked_device_keeps_the_rest_of_its_chain`: build a two-device chain, move devices and assert membership
    follows numbers, remove one member and assert the survivor remains; remove the last and assert both chains are empty;
    `replace_devices_from` clears both.
  - `the_learned_lock_toggles_replaced_by_click` (update existing `a_learned_keyboard_lock_binding_toggles_the_lock_for_its_device`
    and `a_focused_lock_target_toggles_the_selected_device_even_with_automation_locked`): pressing a learned lock target on
    a port sets `{number}`, a second press clears it; with an existing multi chain `{A,B}` a press on A isolates `{A}`, a
    second clears; update all existing `.set_keyboard_lock(Some(n))` / `.automation_lock()` uses in tests to chain
    setters/getters.

  In `tests/devices_live.rs` / `tests/mixer_live.rs`:
  - `the_lock_keys_send_a_normal_strip_click_and_a_shift_chain_click`: click the strip `key_lock_rect`/`auto_lock_rect`
    and the mixer `key_lock`/`auto_lock` keys normally and with Shift truthy in `RawInput` modifiers; assert
    `Request::ClickKeyboardLock { index, chain: false/true }` and the same for automation; learn mode still only picks the
    explicit lock target. Update existing `ToggleKeyboardLock`/`ToggleAutomationLock` assertions.
  - `the_lock_keys_light_for_every_member_of_a_chain`: with `keyboard_locks = vec![2, 3]` and `automation_locks =
    vec![1, 3]`, cells/strips for members paint lit keys and non-members unlit (drive through the chain setters and
    painted-shape/lamp checks already used by the lock live tests).

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --lib device --test devices_live --test mixer_live --test performance` — expected
  FAIL/not compile.

- [ ] **Step 3: Implement the chain state and UI plumbing.**

  - In `performance.rs`: replace `keyboard_lock`/`automation_lock: AtomicUsize` with `ArcSwap<Vec<usize>>` defaulting to an
    empty `Vec`; add `keyboard_locks`, `set_keyboard_locks`, `keyboard_locked`, `automation_locks`, `set_automation_locks`,
    `automation_locked`; make `automation_device()` return the first automation lock or `focus_device()`. Update
    `apply_button`'s `KeyboardLock`/`AutomationLock` arms to use `chain_after_click(&current, number, false)` and
    `set_*_locks`. Update comments.
  - In `device.rs`: replace `toggle_keyboard_lock`/`toggle_automation_lock` with `click_keyboard_lock(index, shift)` and
    `click_automation_lock(index, shift)` using `chain_after_click` over the current chain; in `remove` retain the
    removed number out of both chains instead of clearing the matching single lock; in `replace_devices_from` set both
    chains to empty. Change `Request` variants to `ClickKeyboardLock { index, chain }` /
    `ClickAutomationLock { index, chain }` with doc comments matching mute/solo. Update unit tests in `device.rs`.
  - In `main.rs`: `fill_mirrors` uses `keyboard_locked(device.number)` / `automation_locked(device.number)`; request drain
    calls `self.rack.click_keyboard_lock(index, chain)` / `click_automation_lock(index, chain)`. Update the main unit test
    that sets the automation lock to `set_automation_locks(vec![...])`.
  - In `strip.rs` and `mixer_panel.rs`: send `ClickKeyboardLock`/`ClickAutomationLock` with `chain = ui.input(|i|
    i.modifiers.shift)` (learn mode unchanged); mirrors/lit checks use `keyboard_locked(device_number)` /
    `automation_locked(device_number)` instead of comparing `== Some(number)`; update comments. Update tests' Request
    assertions and add the shift tests.
  - Replace every compile reference to the removed `keyboard_lock()`/`set_keyboard_lock()`/`automation_lock()`/
    `set_automation_lock()` across `src/` and `tests/` (`route.rs`, `ui/mod.rs` with the temporary single-target adapters
    above, `tests/performance.rs`, `tests/keys_live.rs`, `tests/mixer_live.rs`, `midi/route.rs` inline tests) with the
    chain getters/setters; keep single-lock assertions equivalent (`*keyboard_locks() == vec![n]`).

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "locks: keyboard and automation lock chains in the rack and face"`

---

### Task 4: MIDI note routing and performance-map fan-out across chains

**Files:**
- Modify: `rust/crates/acid-app/src/midi/route.rs`
- Modify: `rust/crates/acid-app/src/midi/performance.rs`
- Modify: `rust/crates/acid-app/src/main.rs` (`request_device_index` / scope reads only as needed)
- Test: `rust/crates/acid-app/src/midi/route.rs` inline tests, `tests/performance.rs`, `main.rs` unit tests

**Interfaces:**
- Consumes: Task 3's chain getters/setters and `chain_after_click`.
- Produces: `resolve_devices`, `resolve_effects`, chain note routing, fan-out application, and lock-target MIDI presses.

- [ ] **Step 1: Write failing MIDI behaviour tests.**

  In `midi/route.rs` inline tests:
  - `a_keyboard_lock_chain_sends_a_note_to_every_locked_device_and_the_role_still_gates`: four devices, chain `{1, 3}` with
    device 2 `ControlOnly` and a fourth unlisted; a note opens gates on 1 and 3 only, leaves 2/4 closed; a release closes 1
    and 3. Add device 3 filtered to another channel and assert the locked chain still bypasses its filter (matching the
    single-lock rule). A chain naming a missing number plus a real one plays only the real one; a chain of only missing
    numbers plays nothing (no fallback to focus/filters).
  - Update the existing single-lock test to use `set_keyboard_locks`.

  In `tests/performance.rs`:
  - `focused_device_mappings_fan_out_to_every_automation_locked_device`: three-device rack; lock automation to `{first,
    second}`, select third; a focused CC 74 knob binding moves both first and second cutoff and leaves third unchanged; an
    explicit `Device(first)` binding still moves only first; a focused volume/pan/LFO/replayer binding likewise fans out.
  - `focused_track_effect_mappings_fan_out_to_every_automation_locked_device`: focused `EffectKnob`/`EffectSwitch` for a
    track effect moves/switches both locked devices' focused effect slots and not the selected third.
  - `focused_midi_buttons_across_a_chain_do_not_disturb_explicit_targets`: focused `Solo`/`Mute`/`OctaveUp` and
    `KeyboardLock`/`AutomationLock` behavior: explicit targets stay on `n`; a focused lock binding toggles the selected
    device with a normal press while an automation chain exists; a focused `Solo`/`Mute` uses the primary locked device
    rule (first lock) as documented.
  - `the_primary_automation_device_is_the_first_lock_or_the_selected_device`: `automation_device()` matches the first chain
    member and falls back to `focus_device()` when the chain is empty.
  - Update existing automation-lock tests to chain setters/getters (e.g. `automation_locks() == vec![number]`); the single
    lock tests must still pass behaviourally.
  - `main.rs` test `automation_lock_redirects_focused_requests_to_the_locked_device`: update to
    `set_automation_locks(vec![second])` and pin the focused request still lands on the first locked device.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --lib midi::route --test performance && cargo test -p acid-app --bin takka-acid`
  — expected FAIL/not compile.

- [ ] **Step 3: Implement routing and fan-out.**

  - `route.rs`: replace the single `keyboard_lock()` target branch with `keyboard_locks()`: if non-empty, iterate numbers,
    resolve each to its index in `bus.numbers`, skip missing, require `routes[index].role == Role::PlayAndControl`, and
    call `message::handle(event, &bus.slots[index])`; then return without the filter/focus fallback. Empty chain keeps
    today's focus/filter path.
  - `performance.rs`: add `pub fn resolve_devices<'a>(...) -> Vec<&'a SharedState>` (explicit `Device(n)` -> at most one;
    `Focused` -> every automation-locked number that exists in `bus.numbers`, or `[focus_device()]` when the chain is
    empty) and make `resolve_device` return the first element. Add `pub fn resolve_effects` returning one element for
    non-focused/global scopes and every resolved device's slot or track EQ for a focused track scope. Replace device
    mutations in `apply_dial`, `apply_selector_index`, `apply_selector_next` (LFO Dest per device), `apply_button`, and
    effect dial/switch/on arms with loops over `resolve_devices`/`resolve_effects`; keep `target_current`, pickups,
    `selector_len`, gates and `resolve_effect` on the first/primary device via `resolve_device`/`resolve_effect_scope`.
    Ensure match arms remain exhaustive with no `_`.
  - `apply_button` lock arms use `chain_after_click` (Task 3). `main.rs` focused request resolution stays on
    `automation_device()` (first lock / selected), documented as the primary rule.

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "midi: keyboard and automation chains route to every locked device"`

---

### Task 5: Computer keyboard across a keyboard-lock chain

**Files:**
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/face.rs`
- Test: `rust/crates/acid-app/tests/keys_live.rs`

**Interfaces:**
- Consumes: Task 3's `keyboard_locks`/`keyboard_locked`, existing `keyboard_target`, `HeldKey`, `play_computer_keys`,
  `release_computer_keys`, `face::computer_keys`.
- Produces: chain-aware computer keyboard routing with `HeldKey` device lists and route changes releasing every old device.

- [ ] **Step 1: Write failing live keyboard tests.**

  In `tests/keys_live.rs`:
  - `a_keyboard_lock_chain_plays_every_locked_pitched_device`: two/three `SharedState`s wired into `panel.states` and strip
    cells; set `panel.performance.set_keyboard_locks(vec![second_number, third_number])`; select first; press `Key::A`;
    assert both second and third open at the expected note and first stays empty; release and assert both release to empty.
    Include a locked `Drums` cell in the chain and assert it does not get a note while a pitched member does.
  - `a_chain_containing_the_selected_device_auditions_without_editing_its_face`: lock `{selected, other}`; with `STEP`
    on, press a key and assert no step/roll note was written on the selected device while both selected and other received
    the audition note; release closes both.
  - `changing_the_keyboard_chain_while_a_key_is_held_releases_every_old_device`: press on a two-device chain, then change
    the chain/selection to another device; assert both previous devices' `notes` are empty and no note is wedged.
  - `a_chain_of_only_the_selected_device_keeps_step_editing`: lock `[selected]` and with `STEP` on press a key; assert the
    selected step editor still receives the edit as today (existing single-lock selected behavior).
  - Keep existing single-lock tests updated to `set_keyboard_locks(vec![...])`; `octave_key` on a chain changes octave on
    every target (assert `octave` on both) and record events go to every pitched locked target if record is on.

- [ ] **Step 2: Run the new tests and confirm they fail.**

  `cd rust && cargo test -p acid-app --test keys_live` — expected FAIL.

- [ ] **Step 3: Implement chain-aware keyboard routing.**

  - In `ui/mod.rs`: replace `keyboard_target` with a route resolver returning either the selected device (no chain, a
    chain exactly `[selected]`, or no locked cell/state resolves — existing fallback) or the list of locked pitched/pitched
    and drum targets from `strip.cells` + `states`; expose a helper for `face.rs` to answer `computer_keys` (keys answered
    when the selected face answers or any locked target is not `Drums`).
  - Change `HeldKey` to carry `devices: Vec<usize>` (one entry per key, in press order); update every `HeldKey` construction
    and `let_go_held_key`/`settle_held_keys`/release paths so a note releases on every device in `devices`, and an edit key
    keeps its single selected device when editing. On route identity change (numbers or selected edit target), release all
    held keys on their recorded devices before processing new presses; lost focus also releases all.
  - In `play_computer_keys`: if the route is the selected device, keep the current code path (editing, `placed`, octave on
    selected, release walk). If it is a locked chain, force `editing = false`, iterate every locked non-drum target for
    letter note press/release, record events, and octave `Z`/`X`; skip drum targets for notes/octave; do not touch
    `state.placed`, selected steps/roll or edit walk. `release_computer_keys` uses the same route to release every held
    device.
  - In `ui/face.rs::computer_keys`: if the selected face is `Drums` but a locked chain contains a keyboard-answering kind,
    call `play_computer_keys`; if every target is `Drums`, call `release_computer_keys`; otherwise keep existing dispatch.

- [ ] **Step 4: Run the tests and gates, then commit.**

  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  — all green.
  `git add rust/crates/acid-app/src rust/crates/acid-app/tests && git commit -m "keys: a keyboard lock chain plays and releases every locked device"`

---

### Task 6: Guide, tooltips and pinned facts

**Files:**
- Modify: `docs/guide/src/14-midi.md`, `docs/guide/src/15-keyboard.md`, `docs/guide/src/18-a-rack-of-devices.md`,
  `docs/guide/src/24-the-mixer.md`, `docs/guide/src/26-the-sampler.md`, `docs/guide/src/27-the-poly-sampler.md`,
  `docs/guide/src/33-the-vocoder.md`, `docs/guide/src/35-the-re-player.md`, `docs/guide/src/20-reference.md`
- Modify: `docs/guide/check.sh`
- Modify: `rust/crates/acid-app/src/ui/tips.rs` (four lock tips state the click/Shift-click chain rule)
- Test: `./docs/guide/check.sh`, `tests/tips_live.rs`, `tests/help_live.rs` if they pin words

**Interfaces:**
- Consumes: Tasks 1-5 behavior and exact UI captions `NORM: STD`, `NORM: MAX`.
- Produces: updated book prose and check pins, with no stale "only one device can hold each lock" or "peak-normalised to
  0.89" unconditional claims.

- [ ] **Step 1: Update the guide pages and tips.**

  - Pages 18 and 24: replace "Only one device can hold each lock" / move-the-lock wording with the chain click rule;
    explain every keyboard-lock member hears MIDI and computer-keyboard notes (role gate, filters bypassed), every
    automation-lock member receives focused device mappings, membership follows device numbers when reordered, removing
    one member leaves the rest, and a rack/song load clears both chains. Keep the existing live-state, learn-target and
    template statements.
  - Page 14/15: update `KEY LOCK`/`AUTO LOCK` descriptions to chains; state that a keyboard chain other than the single
    selected device auditions on every locked pitched device and writes no steps/roll notes, while a chain of just the
    selected device keeps stepping/rolling as today (`Z`/`X` moves every locked device's octave).
  - Pages 26/27/35: describe the sample browser's `NORM: STD` / `NORM: MAX` key: `STD` peak-normalises to `0.89`, `MAX`
    lifts quiet recordings under the same `0.89` ceiling, shown only for sampler/polysampler/RE-PLAYER doors, resets to
    `STD` each open; state the scope (ten-second slice for samplers, whole file for RE-PLAYER) and that the vocoder door
    is unchanged. Update the exact normalise sentence in 35 that currently says peak-normalised only.
  - Page 20 reference and `33-the-vocoder`: add the sample-browser row facts; keep the vocoder door's footer unchanged.
  - `tips.rs`: update `DeviceKeyLock`, `DeviceAutoLock`, `MixKeyLock`, `MixAutoLock` `what` strings to say normal click
    isolates/toggles and Shift-click adds/clears the chain (matching mute/solo tips); keep the titles and ids.
  - `docs/guide/check.sh`: update the phase-46 `gone`/positive lock pins so the old single-target wording is gone and the
    chain sentences are required; add pins for `NORM: STD`/`NORM: MAX` and the normalise scope sentences on pages 26/27/35;
    keep the existing sample-browser pins (vocoder footer/facts) passing. Do not pin a screenshot that did not change.

- [ ] **Step 2: Run the guide check and affected tests.**

  `./docs/guide/check.sh` — expected `guide: ok` (fix any missing fact/pin).
  `cd rust && cargo test -p acid-app --test tips_live --test help_live && cargo fmt --check` — PASS.

- [ ] **Step 3: Commit.**

  `git add docs/guide rust/crates/acid-app/src/ui/tips.rs && git commit -m "guide: normalise choices and lock chains"`

---

### Task 7: Whole-branch review and final gates

**Files:**
- Read: `plans/phase 50/01-re-player.md`, this plan, `docs/superpowers/specs/2026-12-25-import-normalise-and-lock-chains-design.md`,
  `git diff main...HEAD`
- Modify: whatever the review findings require, plus `## Progress` in this plan (and `plans/phase 50/00-phase-50.md` link if
  not already updated)

- [ ] **Step 1: Dispatch a fresh read-only reviewer subagent (strong tier).**

  Give it the two plans' `## Files and Interfaces` and `## Global Constraints`, the spec, and the branch diff against
  `main` — not this session's reasoning. Ask the three AGENTS.md questions (does the branch do what the plans say and only
  that; does it break a convention; what is left untested and why).

- [ ] **Step 2: Act on findings yourself, re-run all gates.**

  Fix in-branch, record each finding and ruling in `## Progress`, then:
  `cd rust && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check`
  `./docs/guide/check.sh`
  `pkill -x takka-acid 2>/dev/null || true; pgrep -x takka-acid || true`
  — all green, no lingering process.
  Commit the review record and fixes; finish with a PR from `phase-50-re-player` (never push to `main` directly).

---

## Progress

- [x] Task 1 — done (commit `fe60012`). New `acid_app::normalise` module: `Normalise { Standard, Max }` with derived
  `ALL`/`index`, written-out `label` and `next`, `CEILING = 0.89`, `MAX_RMS = 0.25`, and `apply`; `Standard` is the
  existing peak scale, `Max` scales to peak, raises post-peak RMS below `0.25` to target then runs the symmetric
  min-then-average lookahead limiter (5 ms radius, O(n) deque + prefix sums) with output clamped under `CEILING`. Empty,
  zero, non-finite and bad-gain inputs return false. `patch_library` gained `import_sample_with`/`add_zone_with`/
  `draft_stage_zone_with`; `shape` normalises the kept ten-second slice; `persist` gained `import_sound_with` normalising
  the whole decoded file; existing signatures delegate with `Standard`; `persist::SOUND_PEAK` is an alias of
  `normalise::CEILING` and the unused private `patch_library::PEAK` was deleted. Tests: 7 inline normalise unit tests
  (peak scale, MAX loudness/ceiling, already-loud unchanged, silence/empty/non-finite/one-sample/odd, limiter spike), 2 in
  `tests/patch_library.rs` (ten-second scope with a loud tail, draft/add-zone mode), 3 in `tests/persist.rs` (whole 12 s
  scope, stored WAV matches returned samples, existing Standard path unchanged). Gates: `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all PASS. Task review: approved, no
  Important/Critical findings; minor note that `Normalise::{label, next}` must be wired by Task 2. No blockers.
- [x] Task 2 — done (commit `c4bee0c`). `SampleDoor::offers_normalise(&self)` is written out (`Vocoder` false;
  `SamplerImport`, `DraftZone`, `RePlayer` true). `sample_browser::Browser` gained `normalise: Normalise` (default
  `Standard`; `open` resets, `close` keeps for `main`); `Rows` gained `normalise: Rect` beside `LOAD` with
  `NORMALISE_WIDTH = 116.0`; `draw` paints the `sample-browser-normalise` key `NORM: STD`/`NORM: MAX` (lit on `Max`,
  label/next reused from `Normalise`) only for offering doors, and the vocoder footer keeps its old label start beside
  `LOAD`. `main::apply_sample_door` reads the mode once and passes it to `import_sample_from` ->
  `import_sample_with`, `stage_draft_zone_from` -> `draft_stage_zone_with`, and `land_replayer_sample` ->
  `replayer_panel::land_replayer_sample(..., normalise, data_dir)` -> `import_sound_with`; the vocoder arm is unchanged.
  Tests: `sample_browser_live` (key toggles and paints for sampler/replayer doors, vocoder has no key and keeps footer,
  reset on open with `close` keeping `Max`, sampler/draft door predicate pin), `replayer_live` (Max 12 s import louder
  under ceiling, stored WAV matches returned samples), `sampler_live` (door predicate); `tests/common` gained
  `painted_text_positions`. Gates: `cargo test --workspace`, clippy `-D warnings`, fmt `--check` all PASS. Task review:
  approved; P2 notes only (stale doc comments on `main`'s import functions, a third text-walker copy in `tests/common`,
  optional offering-footer/draft-zone draw assertions, and `apply_sample_door` untestable outside the binary — in
  Progress). Parked P2s stand with the ruling that they are documentation/test-harness polish and the door predicate is
  covered; Task 7 picks up the doc-comment touch-up if still present. No blockers.
- [x] Task 3 — done (commit `03abc8b`). `PerformanceState` lock targets are now `ArcSwap<Vec<usize>>` chains with
  `keyboard_locks`/`set_keyboard_locks`/`keyboard_locked` and `automation_locks`/`set_automation_locks`/`automation_locked`;
  `automation_device()` returns the first automation lock else `focus_device()`. `Rack::{click_keyboard_lock,
  click_automation_lock}` apply `chain_after_click`; `remove` retains chains minus the removed number, `replace_devices_from`
  clears both. `Request` is `ClickKeyboardLock`/`ClickAutomationLock { index, chain }`; strip and mixer lock keys send
  `chain = modifiers.shift` only outside learn mode; `main::fill_mirrors` and mixer lighting use
  `keyboard_locked`/`automation_locked` (`strip_cell` seam added). MIDI lock-target presses use a normal click
  (`chain: false`) and keep their own `Focused` scope on `focus_device()`. Temporary single-target adapters remain in
  `midi/route.rs` and `ui/mod.rs` for Tasks 4/5 as planned. Tests: exhaustive chain transitions and out-of-range in
  `device.rs`; move/remove/replace chain tests and MIDI lock-press isolation in `tests/performance.rs`; Shift-click and
  learn-mode request tests in `tests/devices_live.rs`/`tests/mixer_live.rs`; chain light tests and all compile call sites
  moved to chain setters/getters. Gates: `cargo test --workspace` (2549 passed), clippy `-D warnings`, fmt `--check` all
  PASS. Task review: approved; P2 notes only (strip light test constructs `keyboard_locked` cells itself; `remove` could
  skip stores when the removed number is in neither chain; guide single-lock wording left for Task 6). Parked P2s stand as
  test/polish notes; Task 6 closes the guide wording. No blockers.
- [x] Task 4 — done (commit `8c48040`). `midi/route.rs` replaces the single-lock adapter with a keyboard-chain loop:
  non-empty chain delivers each note to every locked `Role::PlayAndControl` device, skips missing numbers, and returns
  without the focus/filter fallback; empty chain keeps the old path. `midi/performance.rs` adds `resolve_devices` and
  `resolve_effects` over allocation-free `for_each_device`/`for_each_effect_focus`/`for_each_effect_scope` visitors (so
  `tests/no_alloc.rs`'s performance MIDI path stays allocation-free); mutations in `apply_dial`, `apply_selector_index`,
  `apply_selector_next` (LFO Dest per-device), device-scoped `apply_button` arms and effect knob/switch/on fan out to the
  whole automation chain, while readbacks, pickups, selector lengths and gates use the primary (`resolve_device` /
  `resolve_effect_scope`). `main.rs`'s focused request resolution stays on `automation_device()` and its unit test now
  pins a `{second, third}` chain selecting the first. Tests: route chain/role/filter/missing cases; `tests/performance.rs`
  focused device and track-effect fan-out, explicit-target isolation, focused MIDI buttons/locks, primary automation
  device, `resolve_devices`/`resolve_effects` API, existing single-lock tests adapted to chain setters/getters. Gates:
  `cargo test --workspace` (incl. no-alloc), clippy `-D warnings`, fmt `--check` all PASS. Task review: approved; P2
  notes: `resolve_effect_scope` has a redundant `other =>` arm (fix in Task 7 with exhaustiveness), module doc lost the
  "no allocation" sentence (Task 7), `no_alloc.rs` does not yet bind a `Focused` chain binding (Task 7), `resolve_devices`/
  `resolve_effects` have test callers only (Task 7 records the ruling). Task 5 replaces the computer-keyboard adapter;
  Task 6/7 close these notes. No blockers.
- [x] Task 5 — done (commits `08555bc`, fix `919a143`). `ui/mod.rs` replaces the single-target `keyboard_target` with
  `keyboard_route` (selected-face route for no chain / `[selected]` / unresolvable; chain route otherwise), `route_audience`
  over one `pitched_targets` filter using the single written-out `kind_answers_keys`, and `face::computer_keys` dispatch
  that hands keys to a chain member or releases a drums-only target. A chain auditions letters/Z/X/record on every locked
  pitched device (drum targets ignored) without touching `state.placed` or any step/roll editor; a chain of exactly the
  selected device keeps step/roll editing and border walk. `HeldKey` carries `devices: Vec<(usize, Option<u8>)>` — one list
  with `None` as the edit discriminant and `Some(midi)` as an audition note — and a route/selection/chain-order change or
  lost focus releases every recorded device+note pair. Tests (`tests/keys_live.rs`): chain plays pitched targets and skips
  drums with record events on pitched only, selected-in-chain auditions without editing, chain-change release, `[selected]`
  step editing, octave moves every target, focus-loss release on a chain, chain-to-drums release, drum-face release;
  existing single-lock tests moved to chain setters. Gates: `cargo test --workspace` (2552), clippy `-D warnings`, fmt
  `--check` all PASS. Task review: first pass Important fixed — replaced the parallel `devices`/`notes` vectors with one
  `Vec<(usize, Option<u8>)>` and added the focus-loss and drum-only release tests; fix round 1 re-review: all findings
  addressed, no new breakage. Guide's keyboard single-lock sentences are Task 6. No blockers.
- [x] Task 6 — done (commit `00b1d09`). Updated `docs/guide/src/12-songs-and-demos.md`, `14-midi.md`, `15-keyboard.md`,
  `18-a-rack-of-devices.md`, `20-reference.md`, `24-the-mixer.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `29-performance-templates.md`, `33-the-vocoder.md`, `35-the-re-player.md` and `docs/guide/check.sh`; `ui/tips.rs`'s four
  lock tips now state the click/Shift-click chain rule. Normalise prose states `NORM: STD`/`NORM: MAX`, the 0.89 ceiling,
  RMS 0.25 lift-or-unchanged, ten-second sampler scope vs whole-file RE-PLAYER scope, offering doors only, reset on open,
  and the unchanged vocoder footer/screenshot; lock prose states the chain rule, membership by number, removal leaving
  rest, rack/song load clearing, MIDI/computer-keyboard fan-out with role gate/filter bypass, focused device/effect
  fan-out, and audition-only multi-chain (selected `[selected]` keeps editing). `check.sh` added phase-50 pins and `gone`
  guards for retired single-target phrases; `./docs/guide/check.sh` prints `guide: ok`; `tips_live`/`help_live` (9) and
  fmt green. Task review: approved; P2 notes only (new check pins grep raw files causing a few long unwrapped lines;
  `ui/locks.rs` doc comments still say single-lock wording — Task 7 cleanup). No blockers.
- [x] Task 7 — done (review fix commits `379facc`, `41d6de8`). Fresh read-only whole-branch review on the strong tier read
  both phase-50 plans, both specs and the `main...HEAD` diff, and triaged the deferred P2 list. Plan 01 and Plan 02 both
  compliant; convention checks clean (no catalogue `_`/`==`, no font glyph, save contract 46 unchanged, no audio-path
  allocation, no renamed `egui::Id`, harness reused). One Important finding: RE-PLAYER's `PAN` LFO destination was dead —
  face offered `Dest::Pan`, `RePlayerMachine::render` ignored it and `RePlayerMachine`/`RePlayer` had no `pan()` and
  `Machine::pan()` returned 0.0. Fixed in `379facc`: `RePlayerMachine::pan()` mirrors the sampler's sum/clamp over both
  LFOs, `RePlayer::pan()` delegates, `Machine::pan()`'s RePlayer arm calls it, and `a_pan_lfo_is_read_and_clamped` routes
  LFO 1 to `Dest::Pan` and asserts the non-zero clamped pan. Same fix commit folded the triaged trivial P2s: `ui/locks.rs`
  doc wording, `main.rs` import-helper mode docs, `resolve_effect_scope` delegated to the visitor without a wildcard,
  `Rack::remove` skipping no-op chain stores, and a truthful `midi/performance.rs` module doc. Scoped re-review of
  `379facc`: all findings addressed, no new Critical/Important breakage. Residual P2s from the re-review were settled in
  `41d6de8`: deleted the orphaned `pub fn resolve_effect` (rule 9), corrected the module doc's allocation claim (chain
  presses do store a `Vec` off the audio path; visitors allocate nothing), corrected the renderer `pan()` doc, and
  renamed the two misleading test names. Deferred minors accepted with rulings: `check.sh` raw-page pins leaving some long
  guide lines (cosmetic), `tests/no_alloc.rs` not binding a `Focused` two-member chain (visitor is allocation-free by
  construction), strip light test building `keyboard_locked` cells itself (mixer variant exercises the public chain),
  third `Shape::Text` walker copy inside the one `tests/common` harness (rule 11 satisfied), and renderer-level RePlayer pan
  test (machine/wrapper test pins the arithmetic; the renderer arm is a one-line delegate). Final gates after all
  commits: `cargo test --workspace` PASS, `cargo clippy --workspace --all-targets -- -D warnings` clean,
  `cargo fmt --check` clean, `./docs/guide/check.sh` `guide: ok`; no `takka-acid`/`Xvfb` launched. Ready for PR.
