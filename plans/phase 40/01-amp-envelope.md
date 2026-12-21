# 40.01 — ADSR amp envelope for the sampler, polysampler and FM

## What is wrong today

The sampler's ten voices use the 303's fixed VCA envelope: attack 2 ms, decay tied to the tone `DECAY` knob,
sustain 35 %, release 20 ms (`Voice::launch` in `acid-core/src/voice.rs`). The player cannot shape an attack, a
sharp amp decay, a held level or a long release, and `DECAY` is doing two jobs at once (filter and amp).

The FM machine deliberately has no VCA envelope at all: its six DX7 operator envelopes own amplitude, release and
voice lifetime (`acid-core/src/fm/machine.rs`, pinned by `fm_release_tail_is_governed_by_dx7_envelopes_not_a_vca_envelope`).

The acid and drum faces must not change: the acid's `DECAY` remains the shared filter/amp 303 envelope, and the
drum machine's voices keep their kit envelopes.

## Design

### One machine envelope, one legacy rule

A single `acid_core::adsr::AmpEnvSettings` holds the four knob positions `attack`, `decay`, `sustain`, `release` in
`0.0..=1.0`. Each machine keeps one set of settings and each voice keeps its own `Envelope` state:

- **SAMPLER / POLYSAMPLER:** the ADSR *is* the amp envelope of each `Voice`. The tone `DECAY` keeps driving the filter
  envelope; its old amp-envelope role moves to the new amp `DECAY` knob. `Voice::set_decay_knob` stays untouched for the
  acid; a new filter-only setter is used by the sampler.
- **FM:** the ADSR is a **post-DX7 VCA envelope** on each `FmVoice`. At its neutral launch
  (`ATTACK 0 ms`, `SUSTAIN 100 %`, `RELEASE 0 ms`; amp `DECAY` is ignored while sustain is 100 %) the VCA is bypassed
  completely: the DX7 operator envelopes still own amplitude, release and voice lifetime, bit-for-bit. Once an effective
  control moves off neutral (attack > 0, sustain < 100 %, or release > 0), the VCA multiplies the post-filter/accent
  signal; a voice retires when either the DX7 envelopes finish or the VCA envelope reaches idle. Release 0 ms on an
  active FM VCA is an immediate fade, as the control shows.

Launch and migration values:

| Machine | `ATTACK` | `DECAY` | `SUSTAIN` | `RELEASE` | Old saves |
|---|---|---|---|---|---|
| `SAMPLER` / `POLYSAMPLER` | 2 ms | `param::decay_seconds(0.35)` | 35 % | 20 ms | v38 and older migrate `DECAY` from `SavedDevice::knobs.decay`, so the old sound is bit-identical |
| `FM` | 0 ms | 0.13 s (`0.35` position) | 100 % | 0 ms | neutral / VCA bypass, bit-identical |
| `ACID` / `DRUMS` | unused | unused | unused | unused | untouched; no face row and no state read |

A patch pick (`SAMPLER`/`POLYSAMPLER` patch card) keeps changing the six tone dials only, exactly as it leaves `VOLUME`
and the LFOs alone: the amp envelope is the machine's, not the patch's. Old files still open on the sound they
had because migration seeds `DECAY` from the saved tone `DECAY`.

### Ranges, curves and tooltips

`acid-core/src/param.rs` owns the conversion:

- `param::amp_env_ms(k)` = `2001.0f32.powf(k.clamp(0.0, 1.0)) - 1.0`, so attack and release run from **0 ms** at the
  bottom to **2000 ms** at the top, with useful low-end resolution; position 0 is an exact zero.
- `param::amp_env_position_ms(ms)` is the inverse, used to build the legacy 2 ms / 20 ms launch positions.
- Amp `DECAY` reuses `param::decay_seconds(k)` (30 ms to 2 s), the same mapping as the tone `DECAY`, so a migrated
  sampler's amp decay seconds match its old envelope exactly.
- `SUSTAIN` is linear `0..=1` (0–100 %).

Tooltip value strings: attack/release show `0.0 ms`, `2.0 ms`, `20 ms`, `2.00 s`; decay shows `0.13 s`; sustain shows
`35%`. The four knobs are learnable through `LEARN` as explicit device targets; shipped mapping templates are **not**
remapped because all seven are already full (player ruling, option 1).

### Interaction with voices and playback

- **Sampler/poly retrigger:** `note_on` calls `amp_env.gate_on()` from the current level, so retriggering a sounding
  voice does not click. Same-pitch reuse and stealing use the existing pool; `Voice::level()` is still the amp envelope
  level, so the quietest-voice rule follows the new envelope.
- **One-shots and loops:** a one-shot sample still ends when its region ends (source silence); the amp envelope does not
  extend the recording. A sustain-looped zone keeps wrapping while held and throughout the release tail until the
  envelope is idle. `note_off_all` (stop/pause) releases every voice with the new `RELEASE`; `panic()` still cuts to
  silence immediately.
- **Sampler `DECAY` LFO destination:** the LFO route keeps its half-travel offset and moves both decay dials from their
  own base positions (tone/filter decay and amp decay), preserving old migrated behaviour when the two bases match.
- **FM retrigger/stealing:** a new note calls `amp_env.gate_on()`; an inactive voice resets its VCA envelope and starts
  from zero, while a stolen sounding voice retriggers from its current level. `FmVoice::level()` multiplies the DX7 level
  by the VCA level when the VCA is active, so quietest-voice stealing still works. `panic()` silences the VCA too.
- **FM lifetime:** with the VCA neutral, lifetime is exactly `note.is_finished()`. With the VCA active, a voice is
  finished when `note.is_finished() || amp_env.is_idle()`; stop/pause release through the VCA; the existing click-offset
  fade is added after the VCA multiply so it still de-clicks a stolen voice.

### Save format

`SAVE_VERSION` becomes **39**. `SavedAmpEnv { attack, decay, sustain, release }` is appended to `SavedDevice` as
`#[serde(default, skip_serializing_if = "Option::is_none")] pub amp_env: Option<SavedAmpEnv>`, after
`clip_automation`; existing field order and prefix stay unchanged, and acid/drum devices omit the field entirely.

`SavedState::upgraded` fills a missing block per kind: v38 and older sampler/poly devices get
`SavedAmpEnv::legacy(device.knobs.decay)` (bit-identical migration), FM devices get neutral, and acid/drum stay
`None`. A v39 hand-edited sampler with the field absent falls back to its sampler launch; FM falls back to neutral.
Sanitize clamps every position to `0.0..=1.0` and repairs NaN to the machine's launch value. New v39 saves write the
block on sampler/poly/FM only. `SavedAmpEnv` is not a bank/patch field.

### Face, geometry and screenshots

The knob band stays 176 design px tall for every face. Acid and drums keep the whole band as their seven-cell row
(`PanelLayout::knobs` unchanged). On sampler/poly/FM, `layout::knob_rows(l.knobs.area)` splits the same band into:

- a **tone row** of 102 design px: the same seven cells (six tone dials + `ZONE`/`ALGO`), drawn with the existing
  78 design px face size via `knob::tone_face_in(cell, band_height, s)` — moved up about 38 design px, not shrunk;
- a **6 design px gap**;
- an **amp-envelope row** of 68 design px: four equal cells across the panel width, each with a 42 design px dial
  (`knob::env_face(cell, band_height, s)`), captions `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE`.

The tone row keeps its existing egui ids `("sampler-knob", slot)` and `("fm-knob", slot)`; the new row uses
`("sampler-amp-knob", control.index())` and `("fm-amp-knob", control.index())` so no existing drag id moves. The
`ZONE`/`ALGO` steppers move with the tone row and keep their stable string ids (`sampler-zone`, `fm-algo`). The LFO row,
patch heading, performance row and step/roll bands are unchanged.

At the 0.65× smallest window every tone face, selector and amp face stays inside its cell, the two rows never overlap,
and the amp knobs remain hit-testable (dial ≈ 27 × 37 px including caption at 0.65×). Tooltips use new `tips::Control`
entries with distinct titles `AMP ATTACK`, `AMP DECAY`, `AMP SUSTAIN`, `AMP RELEASE`; the face captions stay the short
words. No font glyphs or non-bundled symbols are added.

The new controls are learnable via `LEARN` as `PerformanceTarget::AmpEnv { device: DeviceScope, control: AmpEnvControl }`
(continuous dial, `Device` mapping section, pickup like other knobs). No shipped template table changes; the guide says
how to learn them.

### Guide and pictures

Update `docs/guide/src/26-the-sampler.md`, `27-the-poly-sampler.md`, `28-the-fm-machine.md`, `20-reference.md`,
`README.md`, `14-midi.md` / `29-performance-templates.md` where they enumerate learnable sampler/FM controls, and
`docs/guide/check.sh` pins (amp envelope, four controls, learnability, neutral FM wording). Retake the three face
pictures (`sampler-face.png`, `poly-face.png`, `fm-face.png`) and any card picture whose background now shows the old
knob band (`sampler-card.png`, `sampler-edit.png`, `fm-card.png` as needed), updating their `docs/guide/src/img/README.md`
rows with the exact session/state/commands. `sampler-lfo.png` is a crop of the unchanged LFO row and stays valid unless
its underlying state changes. Acid and drum pictures stay unchanged.

## Files and interfaces

- Create `rust/crates/acid-core/src/adsr.rs`: `AmpEnvSettings` (`attack`, `decay`, `sustain`, `release`),
  `legacy_sampler(decay_knob: f32)`, `sampler_launch()`, `fm_launch()`, `clamped()`, `is_fm_neutral() -> bool`,
  `mapped() -> MappedAmpEnv { attack_ms, decay_seconds, sustain, release_ms }`, unit tests.
- Modify `rust/crates/acid-core/src/lib.rs`: `pub mod adsr;`.
- Modify `rust/crates/acid-core/src/param.rs`: `amp_env_ms(k: f32) -> f32`, `amp_env_position_ms(ms: f32) -> f32`, unit
  tests for the curve/inverse and legacy positions.
- Modify `rust/crates/acid-core/src/voice.rs`: `amp_decay_knob` field, `set_filter_decay_knob(&mut self, knob: f32)`,
  `set_amp_env(&mut self, settings: AmpEnvSettings)`, decay LFO modulation over both bases; `set_decay_knob`/launch
  remain acid-identical.
- Modify `rust/crates/acid-core/src/sampler.rs`: `SamplerMachine.amp_env` / `amp_env_explicit`,
  `SamplerMachine::set_amp_env`, `Sampler::set_amp_env`, `PolySampler::set_amp_env`; legacy path while no explicit
  envelope is set so existing engine tests stay bit-identical.
- Modify `rust/crates/acid-core/src/fm/machine.rs`: `FmMachine.amp_env`, `FmMachine::set_amp_env`, `Fm::set_amp_env`,
  `FmVoice.amp_env` / `amp_bypass` / `amp_decay_knob`, neutral bypass, lifetime/level/tick/panic integration.
- Create `rust/crates/acid-app/src/amp_env.rs`: `AmpEnvControl { Attack, Decay, Sustain, Release }`, `ALL`, `index`,
  `caption`, `value_text`, `read`, `publish`, `tip`, `learn_target`, tests. Add `pub mod amp_env;` in
  `rust/crates/acid-app/src/lib.rs`.
- Modify `rust/crates/acid-app/src/state.rs`: `Parameters.amp_env: AmpEnvSettings`, `AmpEnvParams` atomics on
  `SharedState`, `amp_env()`, `set_amp_env()`, `amp_env_control(control)`, `set_amp_env_control(control, value)`,
  per-kind initialization (`sampler_launch` for sampler/poly, `fm_launch` for FM/others), `snapshot()` includes it.
- Modify `rust/crates/acid-app/src/audio/renderer.rs`: read `params.amp_env`, pass to both samplers and FM each block;
  `SamplerSurface::set_amp_env`; `service_sampler`/`service_fm`.
- Modify `rust/crates/acid-app/src/persist.rs`: `SAVE_VERSION = 39` and version doc, `SavedAmpEnv` type,
  `SavedDevice.amp_env: Option<SavedAmpEnv>`, `saved_device_from`, `apply_device`, `sanitize`, `upgraded` /
  `upgrade_amp_env`, migration tests.
- Modify `rust/crates/acid-app/src/ui/layout.rs`: `knob_rows(area) -> KnobRows { tone: Row, env: Row }`, `AMP_ENV_COUNT`,
  geometry tests at design/0.65/small sizes.
- Modify `rust/crates/acid-app/src/ui/knob.rs`: `tone_face_in(..., band_height, ...)`, `env_face`, tests that both fit
  their cells and that existing `tone_face` remains the acid geometry.
- Modify `rust/crates/acid-app/src/ui/stepper.rs`: `layout_in(cell, band_height, s)`, `Selector.band_height`; existing
  `layout` delegates for acid/old callers; tests.
- Create `rust/crates/acid-app/src/ui/row_env.rs`: shared four-knob amp-envelope row renderer (`read/write`,
  tooltips, learn hover/outline/pick, dirty flag) used by both sampler and FM faces; add `pub mod row_env;` in
  `rust/crates/acid-app/src/ui/mod.rs`.
- Modify `rust/crates/acid-app/src/ui/mod.rs` and `face.rs`: `PanelState.amp_env` mirror, read in
  `face::read_knobs`, initialize defaults; acid/drum paths unchanged.
- Modify `rust/crates/acid-app/src/ui/sampler_panel.rs` and `ui/fm_panel.rs`: draw tone/selector in
  `knob_rows(l.knobs.area).tone`, expose `tone_cells`/`env_cells` (or equivalent), `zone_cell`/`algo_cell` in the tone
  row, call `row_env::draw`, pass `band_height` to stepper. Keep old knob IDs.
- Modify `rust/crates/acid-app/src/ui/tips.rs`: `AmpAttack`, `AmpDecay`, `AmpSustain`, `AmpRelease` catalogue entries
  and `AmpEnvControl` mapping; titles distinct from `DECAY`; tests.
- Modify `rust/crates/acid-app/src/midi/performance.rs`: `PerformanceTarget::AmpEnv { device, control }` plus all
  exhaustive match sites (target kind, section, label, read/write, scope, saved mapping, tests).
- Modify tests: `rust/crates/acid-core/tests/{envelope,sampler,poly_sampler,fm_machine}.rs`,
  `rust/crates/acid-app/tests/{amp_env_live,renderer,persist,performance,tips_live,sampler_live,fm_live,panel_layout,no_alloc}.rs`
  and any test file that addressed sampler/FM tone cells via `l.knobs.cells` (move it to the new tone-row helper);
  add focused coverage for all items in the Tests section.
- Modify docs: `docs/guide/src/{14-midi,20-reference,26-the-sampler,27-the-poly-sampler,28-the-fm-machine,29-performance-templates}.md`,
  `README.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`, and the affected PNGs.

## Tests

- **Core mapping tests:** attack/release map 0 ms at 0 and 2000 ms at 1, inverse round-trips; `legacy_sampler` maps to
  exact old 2 ms / old tone decay seconds / 0.35 / 20 ms; `fm_launch` is neutral; any effective FM control move is not
  neutral; decay uses the tone-decay mapping.
- **Sampler/poly engine tests:** custom attack ramps in; custom decay falls to sustain; sustained level follows
  sustain; release tail lasts the chosen release and then frees the voice; stop/pause release through the ADSR; panic
  cuts immediately; retrigger does not click/flip; quietest-voice stealing follows levels; one-shot sample ends at its
  region end while a sustain loop keeps sounding through release; explicit legacy settings render bit-identically to the
  old path (including an LFO on `DECAY`); both `Sampler` and `PolySampler` wire `set_amp_env`.
- **FM engine tests:** neutral FM with attack 0 / decay ignored / sustain 100 % / release 0 renders bit-identically to
  the no-VCA path and keeps its DX7 release tail; moving attack/sustain/release engages the VCA and changes the shaped
  note; active short VCA release retires a voice before a long DX7 tail; DX7 finish retires a voice before a long VCA
  release; stealing, retrigger and panic with the VCA active stay finite/bounded; active decay modulation works.
- **State/renderer tests:** `SharedState::for_kind` initializes sampler legacy launch and FM neutral; `snapshot` carries
  the four positions; setting a control through `SharedState`/`Parameters` reaches each machine's output; legal
  automation/knob paths remain allocation-free.
- **Persistence tests:** `SAVE_VERSION` pinned at 39; v38 sampler/poly devices migrate `amp_env.decay` from
  `knobs.decay` with legacy A/S/R and load bit-identically; v38 FM migrates neutral; acid/drums omit the block;
  v39 save/load round-trips all four values; missing field on v39 sampler falls back to launch, FM to neutral; NaN/out-of-
  range sanitize to valid values; existing byte-prefix/field-order pins updated.
- **Panel/live tests:** the new row paints `ATTACK`, `DECAY`, `SUSTAIN`, `RELEASE` on sampler/poly/FM (not on acid or
  drums); dragging/wheeling each new knob writes precisely its atomic on all three faces without moving tone knobs;
  tone-row knobs still respond after the move and keep their egui ids; boxes fit and don't overlap at 0.65× and the
  smallest layout, amp faces meet the hit size; tooltips show ASCII titles + value strings; `LEARN` picks an amp knob
  and records `PerformanceTarget::AmpEnv { device, control }` with a mapped outline; shipped template bindings are
  unchanged; acid/drum face tests and geometry remain green.
- **No-allocation tests:** the existing sampler, poly-sampler and FM rack windows run with a non-neutral amp envelope
  and a live envelope sweep/release without allocating.
- **Guide checks:** `./docs/guide/check.sh` passes with new pins; retaken face pictures show the new row and their
  `img/README.md` rows record the sessions and commands.

## Non-goals

- No change to the acid face, acid sound/envelope, drum face, drum kit or drum voice controls.
- No replacement of the DX7 six-operator envelopes; the FM VCA is neutral until moved and never changes a preset's
  sound by default.
- No automation lanes / clip automation targets for the amp envelope; no ADSR stored inside sampler patches or FM
  voices/banks (it is a device document field).
- No remapping of shipped controller templates; no new controller template.
- No new font glyphs, symbols or icons; no change to existing tone/selector/LFO egui ids.
- No sampler import, trim, patch editor, roll, mixer or effect changes beyond the shared test helpers that move with the
  knob band.

## Tasks

1. **Branch and plan.** Create `phase-40-adsr` from updated `main`; write this plan and the phase overview.
2. **Core ADSR settings and sampler/poly amp envelope.** Add `acid-core::adsr` and `param` mappings; extend `Voice`
   with filter-only decay and amp-envelope setters; wire `SamplerMachine`/`Sampler`/`PolySampler::set_amp_env` with the
   legacy-exact path. Write failing unit/engine tests first, implement, run core tests.
3. **FM VCA amp envelope.** Add `FmMachine`/`Fm::set_amp_env`, per-voice VCA state, neutral bypass, lifetime/level/tick/
   panic integration. Failing FM tests first, implement, run core tests.
4. **App state, renderer and persistence.** Add the state atomics/`Parameters`, renderer wiring, `SharedState` per-kind
   defaults, saved `amp_env` block, `SAVE_VERSION` 39, migration/sanitize/apply. Failing state/renderer/persist tests
   first, implement, run app tests.
5. **Face layout and panel controls.** Add the catalogue/tips, layout split, knob/stepper geometry, `row_env`, sampler/FM
   panel updates, panel mirror/read, and live tests for geometry, atomics, tooltips, ids, smallest window and
   acid/drum-unchanged. Failing tests first, implement, run live/layout tests.
6. **MIDI learn target.** Add `PerformanceTarget::AmpEnv` and all match arms/read/write/saved-target/conversion tests;
   panel learn pick and highlight; verify shipped templates unchanged and learn live tests. Failing tests first,
   implement.
7. **Guide and pictures.** Update guide pages, reference, README, `check.sh` pins; retake affected screenshots and update
   `img/README.md`; run `./docs/guide/check.sh`.
8. **Gates, review and PR.** Run `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo fmt --check`, `./docs/guide/check.sh`; include no-alloc coverage; commit, export the branch diff against
   `main`, dispatch a fresh-context subagent reviewer with the Files/Interfaces blocks and diff, act on findings,
   update Progress, push, open the PR and wait for CI. Kill any app/Xvfb started and update graphify.

## Progress

- **Plan written; branch `phase-40-adsr` created from `main` (f539aa4, phase 39 merged).** Player ruled option 1:
  ADSR knobs learnable through `LEARN`, no shipped-template remappings; FM stays in scope with a neutral/bypass launch so
  DX7 patches are unchanged until a knob moves.
- **Tasks 2–4 complete.** `acid-core::adsr`, the ADSR time curve, sampler/poly amp envelope with legacy-exact defaults, FM
  post-DX7 VCA with neutral bypass, state atomics/`Parameters`, renderer wiring, `SAVE_VERSION` 39, legacy sampler migration
  and FM neutral migration, sanitize and round-trip tests. Ruling: FM neutral bypass is exactly no VCA (bit-identical to
  the old path); active FM lifetime retires on either DX7 finish or VCA idle. Cost if wrong: an FM patch with a very short
  DX7 tail cannot be lengthened by a long VCA release, which is documented and tested.
- **Tasks 5–6 complete.** New `knob_rows` split (102/68 design px with 6 gap), `tone_face_in`/`env_face`, `stepper::layout_in`,
  `row_env`, sampler/poly/FM panel wiring, `AmpEnvControl` catalogue/tips, `PerformanceTarget::AmpEnv` with saved target,
  learn pick/hover/outline, panel live tests for geometry, atomics, tooltips, ids/smallest window, learnability, and no-alloc
  active-envelope sweeps. Acid/drum faces untouched; shipped template tables unchanged per the player's ruling.
- **Task 7 complete.** Guide pages 14/20/26/27/28/29, README, reference and `docs/guide/check.sh` pins updated;
  `sampler-face.png`, `poly-face.png`, `fm-face.png`, `sampler-card.png`, `sampler-edit.png` and `fm-card.png` retaken on
  2026-12-20 (`Xvfb :171/:174/:175`, fresh `/tmp/takka-guide-40-*` dirs) with their `img/README.md` rows and session notes
  updated. `./docs/guide/check.sh` passes.

- **Review round (fresh-context read-only subagent, branch diff `main...f4a4cce` against this plan's Files/Interfaces).**
  Verdict: BLOCK on four findings; all acted on:
  - **Critical — v38 rack documents skipped amp-envelope migration.** `load_rack` and `RackDocument::into_saved` now call
    `upgrade_amp_env` before stamping/sanitizing; regression `a_v38_rack_document_migrates_sampler_amp_env` covers a v38
    sampler with tone `DECAY` 0.72 through both load and direct `into_saved`.
  - **Important — an inactive FM voice could reuse a leftover VCA release level.** `FmVoice::start` now calls
    `amp_env.silence_now()` on the inactive branch before `gate_on`; regression
    `fm_inactive_voice_resets_the_vca_before_a_reused_note` retires a voice on its DX7 tail while the 2 s VCA release is
    still non-zero and checks the reused note starts from zero.
  - **Important — missing plan tests.** Added sampler retrigger and envelope-level stealing tests, FM active `DECAY` LFO
    modulation, `PolySampler` in the learn loop, drums amp-env omission (migration and hand-edited sanitize, separate because
    `MAX_DEVICES` is 4), mapped-outline assertion after learning, sampler/FM tone-row egui-id tests, `tone_face_in`/`env_face`
    and `layout_in` geometry tests, shipped-template no-amp-env assertion, and the launch decay tooltip pin. Rulings: the
    FM neutral "no-VCA reference" is the bypass branch itself — the old uninstrumented path no longer exists, and neutral
    bit-identity plus `fm_release_tail_is_governed_by_dx7_envelopes_not_a_vca_envelope` pin it; app-level rendered migration
    identity is not duplicated because core `explicit_legacy_settings_match_the_old_sampler_path_bit_for_bit` and the
    renderer amp-env wiring test cover that chain; retrigger/stealing runs through the shared `SamplerMachine` and the
    poly-specific envelope test already exists.
  - **Important — guide claimed launch `DECAY` about 0.25 s.** `param::decay_seconds(0.35)` is about 0.13 s; corrected guide
    pages 26/28, the plan table and tooltip example, and pinned `AmpEnvControl::Decay.value_text` at `0.13 s`.
  - **Minor fixed:** `performance_complete_live` low-level tone cell uses `sampler_panel::tone_cells`; `sanitize_devices`
    clears a hand-edited `amp_env` on acid/drums; duplicated legacy envelope constants are gone (voice and FM read
    `acid_core::adsr`'s constants).
- **Gates after review fixes (2026-12-20):** `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`, and `./docs/guide/check.sh` all green; no `takka-acid` or `Xvfb` process left running.
- **Superseded by plans 02–05 (2026-12-20):** the plan-01 ruling that an active FM lifetime retires on either DX7 finish
  or VCA idle is replaced by plan 03 — an active VCA holds the DX7 note gated and waits on VCA idle, while neutral bypass
  uses the DX7 lifetime; plan 05's review fix also handles toggling between neutral and active mid-release. The plan-01
  four-equal-cell 42 px amp row is replaced by the one row of three 312 × 56 effect boxes through `ui/boxed.rs`
  (`ADSR`, `LFO1`, `LFO2`, plan 04/05), and the patch select sits in the shared performance row's middle. Screenshots were
  retaken on 2026-12-20 under plan 05.
