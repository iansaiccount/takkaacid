# MONO/POLY roll modes, per-device RANDOM settings and chord density — implementation plan

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of every task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the `RANDOM` box's `DENSITY` and `SCALE` per-device, add a small `MONO`/`POLY` key bottom-left in the
`RANDOM` box on the five devices whose `NOW` currently writes chords (`PolySampler`, `Fm`, `Juno`, `Tx81z`,
`RePlayer`), add a single-note lead-line randomiser for `MONO`, extend chord `DENSITY` to the grid size, and give the
random controls device/mode-aware tooltips.

**Architecture:** `SharedState` per device owns `random_density: AtomicF32`, `random_scale: AtomicU8` and
`random_mode: AtomicU8` (or `RandomMode` catalogue in `ui::randomise`/`state`); `SavedDevice` gains a serde-defaulted
`SavedRandom { density, scale, mono }` appended after `repeat_random` (`SAVE_VERSION` 53 → 54); `SavedState.density`/
`scale` and `PanelState`/`PanelEdit` copies are removed so the focused device's `SharedState` is the one source.
`randomise::randomised_mono` fills the roll note half with a single-note lead line; `randomised_chords` extends its
chord count to `pattern.len()` at full density; `actions::randomise` and `repeat_random::Runner` choose the randomiser
per device kind + mode; `random_box` draws the mode key and dynamic tooltips.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui live-panel tests, mdBook guide/screenshots.

**Spec:** `docs/superpowers/specs/2026-12-29-random-roll-modes-and-save-cleanup-design.md`

## Global Constraints

- Mode key is **face-only** (player ruling): no MIDI `LEARN` target, no saved-target byte, no shipped-template
  change; clicks during a learn session do nothing; stable id `random-mode`.
- Chord-generating device set is exactly `PolySampler | Fm | Juno | Tx81z | RePlayer`; one exhaustive helper/table
  owns it (no `_` arm, no `==` on catalogue enums).
- `DENSITY`/`SCALE`/mode are **per device** (`SavedDevice.random`, `SharedState` atomics, defaults `0.5`/`CHROM`/
  `POLY`); no session-level fallback or migration of old values.
- `MONO`: single-cell notes (one per cell max, no overlaps), `density` probability per cell via 1000 ticks, pitch from
  `scale.members()` in MIDI 36..=59 (C2–B3), at least one note guaranteed, notes held outside a narrower bar kept,
  `pattern.steps` untouched, deterministic by seed; `NOW` and `REPEAT RANDOM` both use it.
- `CHORDS` density curve: `< 1/3` → 2, `< 2/3` → 4, `>= 2/3` → 8 ramping linearly to `pattern.len()` at `1.0`
  (round, clamp to `1..=len`); at 100% one chord per cell; voicing/voice-leading/scale/held-note rules unchanged.
- No change to LFO/audio engines, step/slice randomisers, mixer, top strip, transport row or DRUMS; no new deps.
- Gates from `rust/` after every Rust task: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets
  -- -D warnings`, `cargo fmt --check`; docs task runs `./docs/guide/check.sh`.
- Never push to `main`; one PR at the end of phase 61 with a fresh read-only reviewer.

## Rulings recorded for this phase

1. Per-device `DENSITY`/`SCALE` and `MONO`/`POLY`; default `0.5`/`CHROM`/`POLY`; saved per device; no old
   song-level value migration.
2. Mode key: bottom-left of `RANDOM` box, LFO wave-selector spare-key geometry, caption `POLY` (unlit default) /
   `MONO` (lit), click toggles + dirty, face-only (no MIDI learn), on the five chord-generating devices.
3. `MONO` randomiser and chord density curve as in the design spec (player-approved).
4. Tooltips for `NOW`/`DENSITY`/`SCALE`/`REPEAT RANDOM` and the mode key depend on device type and mode.
5. Save-format cleanup is a **separate task** (plan 02) run after Tasks 1–3 here and before straight-through
   guide/screenshots/review.

## Review Focus

1. **Per-device state:** density/scale/mode survive save/load per device, are independent between devices, switching
   devices shows each device's own dial values/mode, and defaults (`0.5`/`CHROM`/`POLY`) apply when absent; no
   `SavedState`/`PanelState`/`PanelEdit` leftovers of the old session-level copies.
2. **MONO/CHORDS:** MONO produces a single-note line with no overlaps at 0..1 density, scale/range correct, steps and
   out-of-bar notes untouched; chords density reaches grid size with a chord per cell at 100% and stays sparse at low
   densities; NOW and REPEAT RANDOM both honour each device's own mode.
3. **Mode key & tooltips:** key appears only on the five chord kinds, toggles `SharedState` mode + dirty, no learn
   target/outline, captions/lit correct; dynamic NOW/DENSITY/SCALE/REPEAT RANDOM/mode tooltips match device and mode;
   fit/no overlap at 700×400/0.65×/1.0×/1.6×.
4. **Conventions & docs:** no duplicate catalogues/positional maps, no `_`/`==` on catalogue enums, no dead `pub fn`,
   stable ids, ASCII, guide/pins/screenshots truthful, no processes left.

## Files and Interfaces

- Modify `rust/crates/acid-app/src/state.rs`: `SharedState` per-device `random_density: AtomicF32`,
  `random_scale: AtomicU8`, `random_mode: AtomicU8` (or `RandomMode` in `ui/randomise.rs`), getters/setters
  (`random_density`, `set_random_density`, `random_scale`, `set_random_scale`, `random_mode`, `set_random_mode`);
  defaults `0.5`, `Scale::Chromatic`, `RandomMode::Poly`; remove `repeat_random_density`/`repeat_random_scale` names.
- Modify `rust/crates/acid-app/src/ui/{mod.rs, random_box.rs, actions.rs}`, `main.rs`, `repeat_random.rs`: remove
  `PanelState`/`PanelEdit` `density`/`scale`/`scale_knob` and `set_density`/`set_scale`; read/write focused device's
  `SharedState`; `random_box::draw` uses shared density/scale/mode; `actions::randomise` uses shared per-device values
  and kind + mode; `repeat_random::Runner` uses device state density/scale/mode; remove `seed_repeat_random_dials`
  and per-session load/save density/scale in `main.rs`; update demo load path if needed.
- Modify `rust/crates/acid-app/src/ui/randomise.rs`: `RandomMode` catalogue (if housed here), `randomised_mono`,
  `randomised_chords` density curve, `DeviceKind` chord-kind helper/table (or in `device.rs`).
- Modify `rust/crates/acid-app/src/persist.rs`: `SavedDevice.random: SavedRandom` (`density: f32` default 0.5,
  `scale: u8` default 0, `mono: bool` default false), appended after `repeat_random`; remove
  `SavedState.density`/`scale` + old default/helpers; conversions/sanitize per device; `SAVE_VERSION = 54`.
- Modify `rust/crates/acid-app/src/ui/tips.rs` + `random_box.rs`: dynamic tip builders and `hover_tip`; mode key rect
  in `random_box::layout`/`RandomBoxLayout` (bottom-left heading spare geometry, empty on non-chord kinds/DRUMS),
  `random_box::draw`; tooltips for NOW/DENSITY/SCALE/REPEAT RANDOM/mode by device kind + mode.
- Tests: `rust/crates/acid-app/src/{state.rs, ui/randomise.rs, ui/tips.rs}` unit tests; `tests/{persist,
  random_box_live, repeat_random_live, record, perform_live, panel_layout, clear_live, tips_live, face_groups_live,
  learn_live, learn_highlight_live, sampler_live, poly_sampler_live, replayer_live, fm_live, juno_live, tx81z_live,
  chopper_live}.rs` as touched; `rust/crates/acid-core/tests/pattern.rs` if grid helpers change.
- Docs: guide pages (`10-performance-row`, `20-reference`, `26/27/28/31/32/35/36`-family pages, `14-midi` learn list,
  `04-the-face`, etc.), `docs/guide/check.sh`, `docs/guide/src/img/README.md` + affected screenshots.
- Plan 02: `plans/phase 61/02-save-format-cleanup.md` (separate task).

---

### Task 1: Per-device DENSITY/SCALE/mode state and save v54

**Files:**
- Modify: `rust/crates/acid-app/src/{state.rs, persist.rs, main.rs, repeat_random.rs}`, `rust/crates/acid-app/src/ui/{mod.rs, random_box.rs, actions.rs, randomise.rs}`
- Test: `state.rs`/`randomise.rs` unit tests; `tests/{persist, random_box_live, repeat_random_live, record, panel_layout, clear_live, sampler_live, poly_sampler_live, replayer_live, fm_live, juno_live, tx81z_live, chopper_live, perform_live}.rs`

**Interfaces:**
- Consumes: existing `SharedState::{repeat_random_density, repeat_random_scale}`, `PanelState`/`PanelEdit` density/scale/scale_knob, `SavedState.density/scale`, `SavedDevice.repeat_random`, `SAVE_VERSION = 53`.
- Produces: `SharedState::{random_density, set_random_density, random_scale, set_random_scale, random_mode, set_random_mode}`; `RandomMode { Poly, Mono }` (default Poly; catalogue with `ALL`/`index` if used); `SavedRandom { density: f32, scale: u8, mono: bool }` + `SavedDevice.random` (serde default); `DeviceKind::random_chords(self) -> bool` (or equivalent exhaustive helper) available for later tasks; `SAVE_VERSION = 54`.

- [ ] **Step 1: Failing tests.** State: per-device defaults (`0.5`, `Chromatic`, `Poly`), setters/getters and
  independence between two devices. Persist: per-device `SavedDevice.random` round-trips density/scale/mode for
  sampler/chopper/replayer/poly/FM/Juno/TX81Z/RePlayer, JSON field order (`density`, `scale`, `mono` after
  `repeat_random`), defaults when the `random` object/fields are absent, `SavedState` JSON has no `density`/`scale`,
  `SAVE_VERSION` pinned at 54, rack save/load preserves different density/scale/mode per device; panel/device-switch
  tests: density/scale dials read/write focused SharedState and switching devices shows each device's own values.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add `RandomMode` (exhaustive methods, no `_`/`==` misuse) and SharedState atomics/getters/
  setters; remove `repeat_random_density`/`repeat_random_scale` or rename all callers; remove `PanelState`/`PanelEdit`
  density/scale/scale_knob and `set_density`/`set_scale`, sync `scale_knob` UI drag from shared on device switch;
  update `random_box::draw` to read/write `shared.random_density()`/`random_scale()` and mode; `actions::randomise` to
  use shared values; `repeat_random.rs` to use device state random density/scale; `persist.rs` add `SavedRandom` on
  `SavedDevice` after `repeat_random`, conversions/sanitize (clamp density 0..1, scale valid index, mono bool), remove
  `SavedState.density`/`scale`, bump `SAVE_VERSION` to 54 with a simple serde-default note; update `main.rs` load/save/
  demo paths (no `seed_repeat_random_dials`, no panel density/scale save/load); update all tests that referenced the
  removed panel fields/methods. Keep current behaviour identical for focused device (density 0.5/scale CHROM defaults).
- [ ] **Step 4: Run gates** from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`. Green.
- [ ] **Step 5: Commit** (`Store RANDOM density, scale and mode per device`).

---

### Task 2: MONO lead-line randomiser, chord density to grid size, and mode-aware actions

**Files:**
- Modify: `rust/crates/acid-app/src/ui/{randomise.rs, actions.rs}`, `rust/crates/acid-app/src/repeat_random.rs`, `rust/crates/acid-app/src/device.rs` (chord-kind helper if not in Task 1)
- Test: `ui/randomise.rs` unit tests; `tests/{repeat_random_live, record, perform_live, random_box_live, clear_live}.rs`

**Interfaces:**
- Consumes: `RandomMode`/`SharedState::random_mode` from Task 1, `DeviceKind` chord-kind helper, existing `randomise::{randomised, randomised_chords, randomised_slices, rerolled_slices}`, `actions::randomise`, `repeat_random::Runner`/`Roll`.
- Produces: `randomise::randomised_mono(pattern, seed, density, scale) -> Pattern`; updated `randomised_chords` density curve; `actions::randomise` and `repeat_random::Runner` choosing `randomised_chords`/`randomised_mono` per device mode.

- [ ] **Step 1: Failing tests.** `randomise.rs`: `randomised_mono` produces single-cell, non-overlapping notes inside
  the bar, one per cell max, starts distinct, in `scale.members()` and MIDI 36..=59; density 0 → exactly 1 note,
  density 1 → `pattern.len()` notes, intermediate monotonic; deterministic by seed; steps untouched; notes held outside
  a narrower bar preserved; grid kept. `randomised_chords`: counts by density: `<1/3` → 2, `1/2` → 4, `2/3` → 8,
  density `1.0` → `pattern.len()` chords (one chord per cell, 3 notes each at every cell start for 12/16/32 grids);
  counts non-decreasing and clamped to len; voicing/scale/held-note/determinism tests updated for new high-density
  behaviour. Actions/runner: on the five chord kinds `NOW` and `REPEAT RANDOM` use `randomised_mono` when device
  mode is Mono and `randomised_chords` when Poly; Acid/Sampler/Chopper unchanged.
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add `randomised_mono` (shared `Rng`, clear in-bar notes, keep out-of-bar notes, loop cells,
  1000-tick chance, random scale pitch in MIDI 36..=59, guaranteed one note at cell 0, `Note::new(..., at, 1)`); update
  `randomised_chords` `wanted_chords` to the agreed curve (retain tier thresholds 1/3, 2/3 and 8→len linear ramp,
  clamp); update `actions::randomise` match so `Chopper` slices, `Acid|Drums|Sampler` steps, and
  `PolySampler|Fm|Juno|Tx81z|RePlayer` choose chords/mono by `shared.random_mode()`; update `repeat_random::Runner`
  so `Roll::Chords` reads the device's `state.random_mode()` and runs chords or mono (and `Roll::Steps` stays for
  Acid/Sampler; note Sampler is step face; no change); reuse a single `DeviceKind` chord-kind helper (exhaustive).
  Update all affected tests.
- [ ] **Step 4: Run gates** from `rust/`.
- [ ] **Step 5: Commit** (`Add the MONO lead-line randomiser and extend chord density to the grid`).

---

### Task 3: The MONO/POLY selector and device/mode-aware tooltips

**Files:**
- Modify: `rust/crates/acid-app/src/ui/{random_box.rs, tips.rs}`, `rust/crates/acid-app/src/device.rs` if needed
- Test: `ui/random_box.rs`/`tips.rs` unit tests; `tests/{random_box_live, panel_layout, face_groups_live, tips_live, learn_live, learn_highlight_live, sampler_live, poly_sampler_live, replayer_live, fm_live, juno_live, tx81z_live, chopper_live}.rs`

**Interfaces:**
- Consumes: Task 1 `RandomMode`/`SharedState::random_mode`/`set_random_mode`, Task 2 randomisers, `boxed::{paint_key, heading_width, spare geometry}`/`section_box`, `tips::{hover, Tip}`.
- Produces: `RandomBoxLayout.mode: Rect` (empty for non-chord kinds/DRUMS; bottom-left small key matching LFO wave-selector spare geometry), mode key drawing in `random_box::draw` (id `random-mode`, face-only), `random_box` dynamic tooltips for NOW/DENSITY/SCALE/REPEAT RANDOM/mode key via new `tips` dynamic helpers (`hover_tip`/`Tip` builders).

- [ ] **Step 1: Failing tests.** Mode key on all five chord kinds: rect in RANDOM box bottom-left, same geometry as
  LFO wave selector spare key, inside box/heading column, no overlap with title/NOW/DENSITY/scale or AMOUNT; absent on
  Acid/Sampler/Drums/Chopper; caption `POLY` at launch (unlit) and `MONO` after click (lit) with id `random-mode`;
  click toggles `shared.random_mode()` and `panel.dirty`; clicking during learn changes nothing and there is no learn
  outline/target; fit/no overlap at 700×400/0.65×/1.0×/1.6×. Tooltips: NOW/DENSITY/SCALE/REPEAT RANDOM text differs
  for Acid/Sampler step line, Chopper slices, chord kinds POLY (chords up to grid size) vs MONO (single-note lead
  line); mode key tip title/text per current mode and click action; all titles/text ASCII and distinct where needed.
  Dials: per-device density/scale edits publish/write focused SharedState (from Task 1 test coverage, kept green).
- [ ] **Step 2: Run and confirm failure.**
- [ ] **Step 3: Implement.** Add `RandomMode` caption/light helpers (`POLY` unlit, `MONO` lit), rect in
  `RandomBoxLayout`/`random_box::layout` using boxed spare-key geometry anchored bottom-left of heading column only on
  the five chord kinds (`Rect::NOTHING` otherwise), draw with `boxed::paint_key`, click toggles
  `shared.set_random_mode(other)` + dirty when `!learning` (no learn outline/pick/target; tip via dynamic helper).
  Add dynamic `Tip` builders and `tips::hover_tip(response, wants_help, tip)`; update `random_box::draw` to use
  them for `NOW` (Randomise), `DENSITY`, `SCALE`, `REPEAT RANDOM`, and mode key; keep static `Control` entries
  updated to accurate generic text and existing tip tests/types consistent. Update `tips.rs`/live tests and any
  guides? (guide edits are Task 4).
- [ ] **Step 4: Run gates** from `rust/`.
- [ ] **Step 5: Commit** (`Add the MONO/POLY roll-mode key and device-aware RANDOM tooltips`).

---

### Task 4: Guide, pinned facts, help-card decision and screenshots (after player check)

**Files:**
- Modify: guide pages (`04-the-face`, `10-performance-row`, `14-midi`, `20-reference`, `26-the-sampler`,
  `27-the-poly-sampler`, `28-the-fm-machine`, `31-the-juno-106`, `32-the-tx81z`, `35-the-re-player`,
  `36-the-chopper`, `23-pattern-grids`, any other page describing RANDOM/DENSITY/SCALE/NOW/chord density/random
  settings or save-format old versions), `docs/guide/check.sh`, `docs/guide/src/img/README.md`,
  `rust/crates/acid-app/src/ui/help.rs` only if 64-char budget allows.
- Screenshots retaken only after the player has checked the new face control: the five chord-kind face screenshots
  showing the mode key (`poly-face`, `fm-face`, `juno-face`, `tx81z-face`, `re-player-face`), plus any other image
  visibly affected (`img/README.md` rows); add a phase-61 picture-session line and update rows.

**Interfaces:**
- Consumes: Tasks 1–3 + plan 02 cleanup + player approval to retake screenshots.
- Produces: updated guide/pins/screenshots/help decision.

- [ ] **Step 1: Edit the guide** for per-device `DENSITY`/`SCALE`/mode, the `MONO`/`POLY` key on the five chord devices
  (MIDI-learnable per plan 03, along with `REPEAT RANDOM`/`BARS`/`NOW`/`DENSITY`/`SCALE`), `MONO` single-note lead lines, `POLY` chord density up to grid size (2/4/8→grid curve),
  device/mode tooltips, and any save-format/session-default wording changed by plan 02; update
  `docs/guide/check.sh` pins/gone guards; `./docs/guide/check.sh` → `guide: ok`.
- [ ] **Step 2: Help-card decision** — check `help.rs` 64-char line budget; edit only if fits; record decision.
- [ ] **Step 3: Screenshots — only after player approval**; follow `img/README.md`/AGENTS recipe (free Xvfb ≥2000×1400,
  fresh data dir, `WINIT_X11_SCALE_FACTOR=2`, verify window 1960×1340, park pointer away), add phase-61 session line,
  update rows, kill exact app/Xvfb PIDs and verify none remain.
- [ ] **Step 4: `./docs/guide/check.sh` → `guide: ok`**; cargo gates if any Rust changed.
- [ ] **Step 5: Commit** (`Document the MONO/POLY modes and per-device RANDOM settings`).

---

### Task 5: Branch review, fixes and pull request

**Files:** any file findings require; `## Progress`.

**Interfaces:**
- Consumes: whole `origin/main...HEAD` diff (plans 01 + 02), both phases' designs, AGENTS.md.

- [ ] **Step 1: Fresh read-only reviewer** (strong tier) on saved branch diff + specs/plans/AGENTS; report only.
- [ ] **Step 2: Act on findings**, re-run cargo gates + `./docs/guide/check.sh`, record dispositions; re-dispatch if needed.
- [ ] **Step 3: Round review if fixes non-trivial; confirm no Critical/Important.
- [ ] **Step 4: Push branch and open PR against `main`**; record PR link; verify no processes left.

---

## Progress

- **Planning** — done: player confirmed scope (all five chord-generating devices incl. RE-PLAYER), face-only (no
  MIDI learn), per-device `DENSITY`/`SCALE` and mode, chord density up to grid size (2/4 tiers preserved then 8→grid),
  device/mode tooltips, and a separate save-format cleanup task with old songs loading safely without compatibility.
  Design: `docs/superpowers/specs/2026-12-29-random-roll-modes-and-save-cleanup-design.md`.
- **Task 1 (Per-device random state + save v54)** — done: `SharedState` now carries per-device `random_density`/`random_scale`/`random_mode` atomics with getters/setters (defaults `0.5`/`CHROM`/`POLY`); `RandomMode { Poly, Mono }` lives in `ui::randomise` (`ALL`/`index`/`from_index`/`mono`/`from_mono`) and `DeviceKind::random_chords` is the exhaustive five-kind helper (`PolySampler|Fm|Juno|Tx81z|RePlayer`). `SavedDevice.random: SavedRandom { density, scale, mono }` is appended after `repeat_random` with serde defaults and sanitize (clamped finite density, valid scale index), `SavedState.density`/`scale` are gone, and `SAVE_VERSION` is 54. `PanelState`/`PanelEdit` lost `density`/`scale`; `random_box::draw`, `actions::randomise` and `repeat_random::regenerate` read/write the focused device's `SharedState` (`scale_knob` is only a transient `Option<f32>` drag position cleared on device switch/release), and `main` no longer carries or seeds session density/scale. Tests: state per-device defaults/clamps/independence; `RandomMode` and `DeviceKind::random_chords` unit tests; persist per-device rack round-trip, field order, absent `random`/subfield defaults, `SavedState` has no session density/scale, sanitize repair and `SAVE_VERSION = 54` pins; random-box focused-dial and device-switch live tests; updated `repeat_random`, `perform`, `poly_sampler`, `record`, `tips`, `devices`, `rack_recall` and `performance` tests. Gates: `cargo nextest run --workspace` (2893 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all green. Commit `e122475`.
- **Task 2 (MONO randomiser + chord density + actions/runner)** — done: `randomise::randomised_mono` writes a single-cell, non-overlapping lead line from `scale.members()` in MIDI 36..=59 with 1000-tick density probability, a guaranteed first-cell note, and the grid, steps and out-of-bar held notes preserved; `randomised_chords` keeps the `<1/3`/`<2/3` tiers at 2/4 and ramps 8 to `pattern.len()` from 2/3 (one chord per cell at 1.0, clamped to the bar, within `MAX_NOTES`); `actions::randomise` (via a private `roll_for` helper) and `repeat_random::regenerate` choose chords vs mono by each device's `random_mode()` (exhaustive matches); Sampler `REPEAT RANDOM` now routes to `Roll::Steps` via `randomised`, matching its step face (supervisor ruling: it was mismatched under `Roll::Chords`). Tests: MONO determinism/density/empty/held-out-of-bar/range and chord curve/full-density/grid-clamp unit tests; audibility and MIDI range (0..=83) across seeds/grids/scales/densities for `randomised`, `randomised_chords`, `randomised_mono`, `randomised_slices` and rerolled slices; actions per-kind/per-mode exact-seed unit tests; live NOW mono/poly across all five chord kinds; REPEAT RANDOM mono/poly per chord kind plus per-device mode independence; Sampler record expectations updated to `randomised`; poly-sampler full-density test updated for a chord per cell. Gates: `cargo nextest run --workspace` (2905 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`). Commit `85a4e98`.
- **Task 3 (MONO/POLY key + tooltips)** - done: `RandomBoxLayout.mode` is the MONO/POLY key rect at the bottom-left of the RANDOM heading column, using shared `boxed::{spare_key, spare_width}` geometry equal in width/height/bottom inset to an LFO wave-selector spare key, and `Rect::NOTHING` on Acid/Sampler/Drums/Chopper. `random_box::draw` paints it with `boxed::paint_key` (`POLY` unlit default, `MONO` lit), stable id `random-mode`, clicking toggles `shared.set_random_mode` + `panel.dirty`, and it is face-only (no learn outline/target; clicks during LEARN change nothing). `RandomMode` gained `label`/`lit`/`other`. `tips` gained `hover_tip`/`hover_tip_with`/`hover_tip_value` and device+mode-aware `random_now_tip`/`random_density_tip`/`random_scale_tip`/`repeat_random_tip`/`roll_mode_tip`, wired through `controls::switch_key_tip` for NOW/REPEAT RANDOM and hover for DENSITY/SCALE/mode; static `Control::{Randomise, Density, RepeatRandom}` wording updated (old "two, four or eight" removed; `RepeatRandomBars` and `ChopperAmount` unchanged). Tests: `randomise.rs` label/lit/other unit test; `tips.rs` unit device/mode, ASCII, distinct-title and stale-wording guards; live mode-key presence/toggle/lit/captions/tooltip across all kinds, face-only LEARN rule, caption fit and geometry/no-overlap at 700x400/0.65x/1.0x/1.6x, and live device/mode tooltip hover coverage (Acid/Sampler steps, CHOPPER slices/AMOUNT, all five chord kinds POLY vs MONO). Gates: `cargo nextest run --workspace` (2910 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`). Commit `8c7a55f`.
- **Task 4 (Guide, pins, help, screenshots)** — done: guide pages updated (04, 10, 12, 14, 15, 17, 18, 20, 23, 26, 27, 28, 31, 32, 35, 36) for per-device `DENSITY`/`SCALE`/mode (defaults `50%`/`CHROM`/`POLY`, saved with the device, no session-wide values), the bottom-left `POLY` (unlit default)/`MONO` (lit) key on the five chord-generating faces (face-only, no learn target/saved-target byte/template entry, clicks during LEARN change nothing; none on Acid/Sampler/Drums/CHOPPER), `POLY` chord density 2/4 then 8→grid size (one per cell at 100%), `MONO` single-note lead lines (C2–B3 MIDI 36–59, at most one per cell, at least one guaranteed, step half and held notes kept), device/mode-aware tooltips, Sampler `REPEAT RANDOM` rolling the step line like `NOW`, and old songs opening every device on the defaults with no migration; learn lists (14, 20, 26/27/28/31/32/35/36) updated, and plan 02's 12/17/20/24/25 save wording checked consistent. `docs/guide/check.sh` gained Phase 61 pins for the above and gone guards against the old "two, four or eight", "chord progression on the roll faces", "one step in two by default", "chord progression on a PolySampler", session-wide RANDOM wording and old session-wide migration. Help-card decision: `help.rs` unchanged — the current card needs 42 lines (652.8 px of 662 px at 1×, leaving 9.2 px, less than one 13 px line), so an added RANDOM/mode line would fail the 0.65×/1×/1.6× fit test, and the existing prose has no stale RANDOM wording; targeted `cargo nextest run -p acid-app --lib help::tests::the_card_fits_inside_the_panel_at_both_scale_extremes` passed. `./docs/guide/check.sh` → `guide: ok`; no Rust files changed, so the workspace cargo gates were not re-run. Screenshots (`img/README.md` rows and the five chord-face images) were retaken after the player approved the new face key. Phase 61 plan 03 update: the guide pages (04, 10, 14, 20, 23, 26, 27, 28, 29, 31, 32, 35, 36) and `docs/guide/check.sh` pins/gone guards now say every `RANDOM` box control is MIDI-learnable as a device-scoped `PATTERN MAPPINGS` target — `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE` and the `ROLL MODE` toggle on the five chord faces — with the CHOPPER's `AMOUNT` already its own target, an older saved chopper repeat binding still applying as `CHOPPER REPEAT`, and the shipped templates unchanged; the help card remains unchanged (no new gesture), and `./docs/guide/check.sh` is green. Screenshots retaken 2026-12-28 (commit `0cc49f0`, `Retake the phase 61 face screenshots`) in the phase-61 picture session: `poly-face.png`, `fm-face.png`, `juno-face.png`, `tx81z-face.png` and `re-player-face.png` from fresh empty `/tmp/takka-guide-61-*` directories on fresh `Xvfb :301`/`:303`/`:304`/`:305`/`:306` (each `getdisplaygeometry` `2000 1400`, window `1960x1340` at `WINIT_X11_SCALE_FACTOR=2` software GL, pointer parked at 1990,1390, `import -window` uncropped) via `+` at 1898,104 and the nine-kind picker rows at 980,616/664/712/760/808, ten seconds for the notice to clear; each now shows the unlit `POLY` mode key at the bottom-left of the `RANDOM` box's heading column. No other picture shows the changed box on a chord face (`poly-roll.png`'s roll covers the three middle bands, the other faces and cards do not draw the key, and the mixer/card pictures cover the face). `docs/guide/src/img/README.md` gained the phase-61 picture-session line and updated rows for the five images; no guide prose or `check.sh` edits were needed. `./docs/guide/check.sh` → `guide: ok`. Also recorded: wishlist clean-up commit `4c5c13f` (`Prune shipped entries from the wishlist`). The debug app and each `Xvfb` server were killed by exact PID and `pgrep` confirmed no `takka-acid` or `Xvfb` started by the session remained.
- **Task 5 (Review, fixes, PR)** — done: fresh read-only strong-tier reviewer ran on `.superpowers/phase61/branch.diff` (72 files, +5089/−25760) before fixes and reported **OK with notes** (no Critical, 2 Important, 5 Minor). All findings were acted on in commit `67489c9`:
  - **Important 1 (duplicate chord-kind lists in `actions::roll_for`, `repeat_random::pump`, `ui::tips`)** — fixed: moved `RollFace` and `DeviceKind::roll_face()` to `device.rs`, derived `random_chords()` from it, and branched on `kind.roll_face()` in all three (with `actions::roll_for` keeping the old step randomiser for `RollFace::NoBox`/Drums).
  - **Important 2 (dead `pub fn`)** — fixed: deleted `tips::hover_tip_value` (only `learn::hover_tip_value` has callers).
  - **Minor 3 (`randomised_mono` dropped notes when the note table was full)** — fixed: shared `place_note` helper keeps held out-of-bar notes when there is room and replaces a held out-of-bar slot when full (used by mono and chords); new unit test `randomised_mono_lands_even_when_the_note_table_is_full_of_held_notes` pins the density-0 guarantee and every cell at density 1.
  - **Minor 4 (stale save wording)** — fixed: `persist::apply_saved` doc says empty `devices` pours the default device; `tests/persist.rs` message says songs carry the current format version.
  - **Minor 5 (guide overclaim about old files)** — fixed: `17-trouble.md` says a file whose binding target uses a retired shape is treated as unreadable with demo/status-line fallback; pins still green.
  - **Minor 6 (missing device-switch mode live test)** — fixed: added `the_mode_key_follows_the_focused_chord_devices_own_mode` covering FM `POLY` → JUNO `MONO` → FM `POLY` caption and lit/dark key.
  - **Minor 7 (`target_current` mode state vs painting)** — fixed: `midi/performance.rs` reads `RandomMode::mono()` instead of `.lit()`.
  Gates after fixes: `cargo nextest run --workspace` (2880 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all green. PR: https://github.com/iansaiccount/takkaacid/pull/110.
