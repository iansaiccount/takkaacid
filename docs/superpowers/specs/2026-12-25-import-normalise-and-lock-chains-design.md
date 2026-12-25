# Import normalise and lock chains — design

## Intent and why

Imports on the three sample-driven machines sound quiet: the SAMPLER and POLYSAMPLER peak-normalise the first ten
seconds to `0.89`, and the RE-PLAYER peak-normalises the whole file to `0.89`. Peak normalisation leaves a recording with a
strong transient or a low crest factor quiet, so the player wants a choice at import time: standard peak normalisation or
**`MAX` level**, which lifts the body of a quiet recording under a ceiling without clipping the peaks. The scope follows the
machine: the samplers normalise the ten-second slice they keep, the RE-PLAYER normalises the whole file it plays.

The keyboard and automation locks are single targets today: clicking another device's lock moves it there. The player wants
them to work like the mute and solo chains from phase 49 — a normal click isolates/toggles a device, a `Shift`-click adds it
to the chain or clears the chain — so several devices can receive keyboard input or focused automation at once.

## Goals

- Every import door used by the SAMPLER, POLYSAMPLER and RE-PLAYER offers a normalise choice with two modes:
  - **`STD`** (the default and existing behaviour): peak-normalise to `0.89`.
  - **`MAX`**: peak-normalise to `0.89`, then if the RMS is below `0.25` (`-12 dBFS`) raise the level to that target RMS
    through an offline lookahead limiter with a `0.89` ceiling, so quiet recordings get louder without any sample exceeding
    the ceiling. A recording already at or above the target RMS is unchanged from `STD`.
- The chooser is the same `NORM: STD` / `NORM: MAX` key in the sample browser footer, shown only for the sample doors
  (`SamplerImport`, `DraftZone`, `RePlayer`); the vocoder's `SAMPLE` door keeps today's behaviour and layout.
- The samplers' normalise scope stays the ten-second slice they keep (`patch_library::shape`); the RE-PLAYER's scope is the
  whole decoded file (`persist::import_sound`).
- Keyboard and automation locks become chains of device numbers with the exact phase-49 `chain_after_click` rule:
  - normal click: if the clicked device is the only member, clear the chain; otherwise replace the chain with `{clicked}`;
  - `Shift`-click: if the clicked device is in the chain, clear the whole chain; otherwise append it.
- Every device in the keyboard-lock chain receives MIDI notes (role still gates, filters are bypassed) and computer-keyboard
  notes; every device in the automation-lock chain receives device-scoped `FOCUSED` mappings. Explicit `DEV n` targets,
  rack/global targets and selection actions stay unchanged.
- Guide prose, tooltips and `docs/guide/check.sh` pins describe both features. No save-file change: locks remain live
  performance state and `SAVE_VERSION` stays `46`.

## Non-goals

- No normalise option for the vocoder, drum kits or factory patches; no re-normalising existing stored samples or patches.
- No change to the samplers' ten-second cap, loop/one-shot shaping, pitch measurement, or to the RE-PLAYER's uncapped
  decode.
- No preview change: the browser's looped preview stays the raw decoded file.
- No multi-target step/roll entry: with a keyboard-lock chain other than the single selected device, the computer keyboard
  auditions on every locked device and writes nothing into any face.
- No save-file field for the normalise choice or locks; the choice resets to `STD` whenever the browser opens.
- No change to focus/mute/solo chain behaviour, no new shipped controller template bindings, and no screenshot retake (the
  only browser screenshot is the vocoder door, whose footer is unchanged).

## Constraints

- The normalise arithmetic and its ceiling live in one module, `crate::normalise`; the sampler and replayer import paths
  both call it, so the ceiling and both modes have one implementation. `persist::SOUND_PEAK` remains an alias of that
  ceiling rather than a second literal.
- The audio callback does not read `PerformanceState`; the lock chains are stored in `ArcSwap<Vec<usize>>` cells read by
  the MIDI thread, panel and router without a lock. No audio-path allocation or lock is added.
- No `_` arms or `==` on catalogue enums; `Normalise` uses the catalogue's `ALL`, derived `index` and written-out matches.
- `DeviceKind` and `PerformanceTarget` matches remain written out; the new `SampleDoor` capability is an explicit arm.
- Existing `egui::Id`s stay unchanged; new keys get new ids (`sample-browser-normalise`).
- Gates after every Rust task: `cd rust && cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`. Run `./docs/guide/check.sh` when the guide moves. Kill any `takka-acid`/`Xvfb` launched.

## Approaches considered

- **A single normalise mode with a higher peak ceiling.** Rejected: `0.89 -> 1.0` is only about 1 dB and does not fix a
  high-crest recording whose body is quiet under one loud peak.
- **A loudness target with a self-choosing gain clamp.** Rejected: clamping the gain to `ceiling / peak` is exactly peak
  normalisation, so `MAX` would never be louder than `STD`. The chosen design keeps a real RMS target and uses an offline
  lookahead limiter to hold peaks under the ceiling.
- **A soft clipper for the ceiling.** Rejected: saturated peaks change the sample's timbre. The chosen limiter only reduces
  gain around peaks, leaving waveform shape intact, with a symmetric window whose minimum-then-average envelope is bounded
  by the per-sample ceiling gain.
- **Fixed atomic slots per device for lock chains.** Rejected: device numbers are not bounded by `MAX_DEVICES` over a
  session, and multi-word fan-out with atomics can tear across threads. An `ArcSwap<Vec<usize>>` snapshot gives one atomic
  swap and a lock-free load.

## Design

### Normalise module

`rust/crates/acid-app/src/normalise.rs` owns:

```rust
pub enum Normalise { Standard, Max }
impl Normalise {
    pub const ALL: [Normalise; 2];
    pub fn index(self) -> usize;       // ALL.iter().position(..)
    pub fn label(self) -> &'static str; // "STD", "MAX"
    pub fn next(self) -> Self;          // ALL[(index + 1) % ALL.len()]
}
pub const CEILING: f32 = 0.89;
pub const MAX_RMS: f32 = 0.25;
pub fn apply(samples: &mut [f32], rate: f32, mode: Normalise) -> bool;
```

`apply` returns `false` for an empty slice or a non-finite/zero peak and leaves the samples untouched in that case. `STD`
scales by `CEILING / peak`. `MAX` first applies that same peak scale; it then computes the RMS of the scaled slice and, if
the RMS is finite and below `MAX_RMS`, scales by `MAX_RMS / rms` and runs the limiter:

- `desired[i] = if |x[i]| > CEILING { CEILING / |x[i]| } else { 1.0 }`;
- `min_env[i]` is the sliding minimum of `desired` over the symmetric window `i ± r`, where `r = max(1, round(0.005 * rate))`,
  computed in O(n) with a monotonic deque;
- `env[i]` is the sliding average of `min_env` over the same window, computed in O(n) with a running sum;
- `x[i] = (x[i] * env[i]).clamp(-CEILING, CEILING)`.

For every `j` in the average window around `i`, `min_env[j] <= desired[i]`, so the average is also `<= desired[i]` and no
sample exceeds `CEILING`; the clamp is only the float-rounding guard.

`patch_library::shape` calls `normalise::apply(&mut whole, rate, normalise)` on its ten-second `whole` slice; the existing
region traversal runs on the same slice. `persist::import_sound` calls it on the whole decoded file. Existing public
functions gain `_with` variants carrying the mode (`import_sample_with`, `add_zone_with`, `draft_stage_zone_with`,
`import_sound_with`) and the existing signatures delegate with `Normalise::Standard`, so the default path stays one call
every existing test already exercises.

### Sample browser and doors

`Browser` gains `pub normalise: Normalise` (default `Standard`; `open` resets to default, `close` keeps whatever the
player chose so `main` can read it after the close). `Rows` gains `pub normalise: Rect` laid out beside `LOAD` in the
footer; `draw` paints a key `sample-browser-normalise` captioned `NORM: STD` or `NORM: MAX` (lit for `MAX`) only when
`SampleDoor::offers_normalise` is true, and a click advances `normalise.next()`. `SampleDoor::offers_normalise(&self)` is written
out: `Vocoder` false; `SamplerImport`, `DraftZone` and `RePlayer` true. For a door that does not offer it, the selected
label keeps its old start beside `LOAD`.

`main::apply_sample_door` reads `panel.sample_browser.normalise` once and passes it through:
`import_sample_from(path, normalise)` -> `import_sample_with`, `stage_draft_zone_from(path, normalise)` ->
`draft_stage_zone_with`, `land_replayer_sample(number, path, normalise)` ->
`replayer_panel::land_replayer_sample(panel, shared, path, rate, normalise, data_dir)` -> `import_sound_with`.

### Lock chains

`PerformanceState` replaces its two `AtomicUsize` lock cells with `ArcSwap<Vec<usize>>` chains:

```rust
pub fn keyboard_locks(&self) -> Arc<Vec<usize>>;
pub fn set_keyboard_locks(&self, numbers: Vec<usize>);
pub fn keyboard_locked(&self, number: usize) -> bool;
pub fn automation_locks(&self) -> Arc<Vec<usize>>;
pub fn set_automation_locks(&self, numbers: Vec<usize>);
pub fn automation_locked(&self, number: usize) -> bool;
pub fn automation_device(&self) -> usize; // first lock, else focus_device()
```

`Rack::toggle_keyboard_lock`/`toggle_automation_lock` become `click_keyboard_lock(index, shift)` /
`click_automation_lock(index, shift)` using `chain_after_click`; `Rack::remove` drops the removed number from both chains
(leaving the rest alone), and `replace_devices_from` clears both. `Request::{ToggleKeyboardLock, ToggleAutomationLock}`
become `ClickKeyboardLock { index, chain }` / `ClickAutomationLock { index, chain }`; strip and mixer keys read Shift like
`S`/`M` already do. Mirrors (`fill_mirrors`, strip cells, mixer keys) use `keyboard_locked`/`automation_locked`.

Device-scoped application fans out through `resolve_devices(state, bus, scope) -> Vec<&SharedState>` (explicit `Device(n)`
yields one; `Focused` yields every automation-locked device, or the selected device when the chain is empty).
`resolve_device` stays as the first element for single-value readbacks, pickups, selector lengths and gates.
`apply_dial`, `apply_selector_index`/`apply_selector_next` and device-scoped `apply_button` arms loop over the resolved
devices; `resolve_effects(state, bus, focus)` does the same for a focused track effect's slot/EQ. Lock-target button
bindings apply `chain_after_click(current, number, false)` (MIDI has no Shift), and their own `Focused` scope stays the
selected device.

The router checks `keyboard_locks()`: when non-empty it delivers the note to every locked device whose role is
`PlayAndControl`, skips numbers not in `bus.numbers`, and returns without falling back to filters or focus. The computer
keyboard resolves its route from the same chain: no lock or a chain of just the selected device keeps today's
selected-face behaviour including step/roll editing; any other chain auditions the letter keys, `Z`/`X` and record events
on every locked pitched device (drum devices ignore keys), and never edits a face. `HeldKey` records every device a key
went to and releases all of them when the key lifts or the route/selection changes.

## Tests that make it safe

- `normalise` unit tests: `STD` equals the existing peak scale; `MAX` raises a quiet high-crest signal's RMS above `STD`
  with every sample `<= CEILING`; `MAX` leaves an already-loud signal at the `STD` result; silence/empty/non-finite peak
  returns false; no panic for one-sample/odd lengths; limiter envelope never exceeds the ceiling gain.
- `patch_library`/`persist` import tests for both modes, proving the ten-second sampler scope and the whole-file replayer
  scope, the stored WAV and returned samples agree, and the existing `STD` path is byte-for-byte unchanged.
- `sample_browser_live`: the normalise key appears and toggles for `SamplerImport`/`DraftZone`/`RePlayer`, does not appear
  for `Vocoder`, resets on open, and `land_replayer_sample` with `MAX` stores the raised RMS under the ceiling.
- Lock chain model tests: every `chain_after_click` transition on both locks, rack remove leaves the rest, replace clears;
  MIDI note routing to two locks, role gating, missing number; automation fan-out to two devices leaves the selected third
  untouched while explicit `DEV n` stays put; focused effect fan-out; learned lock target isolates/clears with a normal
  press; strip/mixer Shift-click sends `chain: true`; computer keyboard plays both locked devices and releases both on
  route change; single-lock and edit behaviour regressions.
- Guide `check.sh` pins the new normalise wording and chain rule and guards the retired "only one device" claim.
