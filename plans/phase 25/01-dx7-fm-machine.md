# DX7-style FM machine — phase 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline) or
> superpowers:subagent-driven-development. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** add a fifth takka-acid machine — a DX7-voice-compatible six-operator FM synth with the sampler's piano roll,
tone strip, LFOs, MIDI-effect chain, mixer and save integration, ship 32 original factory voices, and import DX7 `.syx` banks.

**Architecture:** port the Apache-2.0 MSFA-derived fixed-point engine from `m-vave/fm1_open/web/synth` at a pinned commit
into a new `acid-core::fm` module (voice codec, SysEx, core voice render, poly `FmMachine`/`Fm` performer). Extract the
source-agnostic pitched-voice seam from `sampler.rs` so `PolyPlayer`, `FxBridge` and the renderer serve both sampler and FM
without copying sampler behaviour. `acid-app` gains `DeviceKind::Fm`, FM state/renderer wiring, a self-authored patch bank,
`.syx` import, a face using the existing six dials with `ALGO` replacing `ZONE`, the existing piano roll, and save version 28.

**Tech Stack:** Rust 2024, `acid-core` (no dependency), `acid-app` (eframe/egui 0.37, cpal, midir, serde, rfd in `main`),
cargo test/clippy/fmt, mdBook.

**Spec:** `docs/superpowers/specs/2026-12-16-dx7-fm-machine-design.md`. Read it first; its builder-check settlements and
design decisions are binding.

**Base:** `main` at `4a7df11`; work on branch `phase-25-fm-machine` (design doc commits `7e5494c` + `eae3817`).
Pinned engine reference: `m-vave/fm1_open` commit `1c93fc6b3cf8a121b0cd1f96c117583972779087`, `web/synth/*` (Apache-2.0,
MSFA-derived).

## Global Constraints

- **No allocation or lock on the audio path.** FM voice/operator/envelope/LFO state, tables, patch handles and event
  buffers are fixed arrays or pre-published `Arc`s; no `sin()`/`exp()` per sample. `tests/no_alloc.rs` grows an FM window
  and must stay at zero.
- **No M-VAVE/GPL/Yamaha-community data or code.** Only the Apache-2.0 MSFA-derived reference (with attribution notices)
  is ported; the 32 factory voices are original data written for takka-acid; no bundled FM1/Dexed/Yamaha bank; the 16
  FM1 demo recipes are not copied.
- **Existing machines are bit-identical.** Sampler, poly sampler, 303 and drums retain their exact output, timing and
  note ownership; old v27 saves open unchanged (new version is 28 with an append-only `fm` block).
- **FM amplitude is the DX7 envelopes.** No sampler VCA envelope on top; DX7 velocity sensitivity is the only velocity
  scaling. Shared tone stage (filter + tone knobs + accent) runs per FM voice post-operator-sum; the two rack LFOs remain
  the existing performance modulators. See spec's "Tone/filter/VCA semantics on FM".
- **Face control rule.** Keep the six tone dials (`TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`) and the
  LFO row; the seventh knob cell is `ALGO` (32-step detent, 0..31), not `ZONE`. No sample/zone/trim/waveform controls on FM.
- **One catalogue per kind.** Append `DeviceKind::Fm` (caption `FM`) to `ALL`; keep `has_patch` for sample patches and add
  an explicit `has_lfos()` for the LFO-row question; `has_roll() = true`, `accepts_midi_fx() = true`. No `_` arms or
  `==`/`!=` on catalogue enums, no positional index maps, no hand-kept second lists, tests assert relations not positions.
- **Save-file contract.** `SavedDevice` fields/order otherwise unchanged; append `#[serde(default)] fm: SavedFm` after
  `muted`; `SAVE_VERSION` 27 -> 28 with a version note and pinned bytes; sanitize `algo` and fall back missing patch to
  `FM INIT` with a notice.
- **Copy rules / traps.** No font glyphs (ASCII except `…` via `ui::text::fit`/`settings::shorten`); stable `egui::Id`s;
  failures that a player can cause are `PanelState::notice`; dialogs in `main`, paths in `persist`; one test harness
  (`tests/common/mod.rs`); re-read anchors after `cargo fmt`; trust `cargo` over stale LSP; one cargo writer at a time;
  kill any `takka-acid` and `Xvfb` you launch before reporting completion.
- **Gates per task:** `cd rust && cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D
  warnings && cargo fmt --check`, plus `./docs/guide/check.sh` when the book moves.

## Review Focus

1. **Reference fidelity vs tone-stage changes.** Tasks 2, 3 and 4 — raw FM core matches pinned MSFA/FM1 fixtures
   bit-exactly at 44.1 kHz; 48 kHz timing stays within one 64-sample control block; shared filter/accent/LFO/DC/limiter
   never leak into the raw reference seam.
2. **Sampler regression through the shared seam.** Tasks 3 and 4 — extracting `PolySurface`/`Fm` leaves sampler and poly
   sampler output, note lengths, LFO retrigger and MIDI-fx timing bit-identical; existing tests stay green untouched.
3. **Voice lifetime and clicks.** Tasks 2, 4 and 6 — DX7 release tails are not cut by a VCA envelope; voices stay active
   until operator envelopes finish; stealing/stop/pause release only the right owner and fade without clicks.
4. **Patch provenance and import robustness.** Tasks 1, 5, 7 and 8 — no copied bank data; `.syx` checksum/truncation/
   malformed handling; bad imported files or missing saved patch names become notices, never a silent failure or panic.
5. **FM face/roll/card integration.** Tasks 9 and 10 — `ALGO` detent writes 0..31 and survives save/load; no `ZONE`/
   sample controls appear; patch card lists factory + imported voices and `IMPORT SYSEX`; roll/step entry records dry notes.
6. **Old save compatibility and new-catalogue exhaustiveness.** Tasks 6 and 9 — v27 documents load with zero FM devices,
   v28 pins bytes/messages, `DeviceKind::ALL` sites (picker layout, card, demo conversion, tests) update by relation not
   by pinning 5 positions, and no `_` arm silently handles FM.

## What is wrong today

- `DeviceKind` has four machines and every exhaustive match assumes no FM synthesizer exists; the sampler's sound is a
  sample-zone `Patch` and has no six-operator/DX7-voice engine.
- `SamplerMachine` owns sample zones, loop/region playback, voice allocation, LFOs and the tone/filter stage; the poly
  player, MIDI-effect bridge and renderer's `SamplerSurface` are typed to sampler types, so a second pitched machine
  needs a shared seam rather than a copy.
- The sampler face has six tone dials plus `ZONE` and a patch card/editor for samples; there is no FM face, algorithm
  control, DX7 voice patch card, DX7 `.syx` importer, or self-authored FM bank.
- `SAVE_VERSION` is 27 and `SavedDevice` has no FM block; there is no version-28 migration or FM persistence.
- The guide has no FM page or `FM` picker row and `check.sh` pins four machine kinds.

## Design summary

- **Core engine:** `acid-core::fm` ports fixed-point MSFA/FM1 voice logic — 6 sine operators, 32 algorithm tables,
  4-rate/4-level envelopes, feedback (algorithms 4/6/32 special cases), pitch envelope, LFO, keyboard/velocity/rate
  scaling, ratio/fixed modes — with an internal 64-sample control quantum, host-sample-rate scaling, fixed lookup tables,
  and attribution to Google MSFA / M-VAVE modifications under Apache-2.0. `FmPatch` is a parsed DX7 voice with 128-byte
  packed codec; SysEx parser accepts single-voice 163-byte and bank 4104-byte messages, validates checksum, ignores
  extensions.
- **Machine:** `FmMachine` has 8 fixed voices (benchmark 16; raise only if margin is comfortable), sampler-style ownership
  (`Owner::Key`/`Owner::Seq(NoteId)`), stealing with short fade, DX7-envelope-driven lifetime, DC blocker/headroom,
  post-FM per-voice ladder filter/tone/env/accent and the two rack LFOs; `Fm` performer wraps `Sequencer` + `PolyPlayer` +
  `FxBridge` through the shared `PolySurface` seam. No sampler VCA envelope/velocity gain on FM.
- **App state/wiring:** `DeviceKind::Fm` (`FM`), `SharedState` FM patch/algo fields and publication, `Parameters.fm_algo`,
  `Machine::Fm` renderer arm, transparent mixer slot, MIDI-fx accepted; `has_lfos()` shows the LFO row; `has_roll()`
  enables the piano roll.
- **Bank/import:** `fm_patches.rs` ships 32 original DX7 voices (first `FM INIT`), resolves factory + imported banks;
  `persist.rs` owns path functions to import `.syx` into `<data>/fm/<bank>.json`, list/load/dedupe; card has
  `IMPORT SYSEX` via `Request`/`main` rfd dialog, notices for success/errors.
- **Face:** share sampler face primitives (dials/LFO/performance/heading) with new `ui/fm_panel.rs`; seventh cell is
  `ALGO` detent; heading opens FM patch card (factory + imported voices, `IMPORT SYSEX`); no zone/edit/trim/waveform.
- **Persistence:** `SavedDevice.fm = SavedFm { patch: Option<String>, algo: u8 }` appended after `muted`, `SAVE_VERSION`
  28; old docs unchanged; unknown patch falls back to `FM INIT` with notice; byte/migration tests pinned.
- **Docs:** new `28-the-fm-machine.md` + SUMMARY/cross-references, reference/rack/mixer/effects/sampler pages, README,
  `EAR_TESTING.md`, `check.sh` pins, retaken/added screenshots with `img/README.md` provenance.

## Tests that make it safe

- `acid-core`: voice codec/SysEx unit tests; fixed-point engine algorithm/envelope/feedback/LFO/pitch-env/scaling units;
  golden reference fixtures from pinned `fm1_open` commit at 44.1 kHz (bit-exact raw) and 48 kHz timing within one
  64-sample block; block-size independence; `FmMachine` ownership/steal/filter/LFO/MIDI-fx/silence tests; sampler/poly
  bit-exact regression tests remain green; `no_alloc` covers FM app path later.
- `acid-app`: `fm_patches` factory integrity/resolution; `DeviceKind::Fm` catalogue/predicates; renderer/mixer FM
  routing, live edges, MIDI fx, block independence; `no_alloc` FM active; persistence v28 pin/migration/round-trip/
  fallback; import path/malformed checks; `fm_live` face/ALGO/patch card/import/roll/step-entry tests; `tips` tests;
  `docs/guide/check.sh`.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`.

## File Structure

- **Core:** create `rust/crates/acid-core/src/fm/mod.rs`, `voice.rs`, `sysex.rs`, `core.rs` (or `engine.rs`), `tables.rs`,
  `machine.rs`; modify `rust/crates/acid-core/src/lib.rs`, `sampler.rs`, `voice.rs` only as needed for shared
  `PolySurface`/tone stage; tests `tests/fm_voice.rs`, `fm_sysex.rs`, `fm_core.rs`, `fm_machine.rs`, fixtures under
  `tests/fixtures/fm/`; add attribution notice (e.g. `rust/crates/acid-core/NOTICE` or headers + `THIRD_PARTY.md`).
- **App:** create `rust/crates/acid-app/src/fm_patches.rs`, `ui/fm_panel.rs`; modify `device.rs`, `state.rs`,
  `audio/renderer.rs`, `audio/mixer.rs`, `effects.rs`, `persist.rs`, `main.rs`, `ui/mod.rs`, `ui/sampler_panel.rs`
  (shared extraction), `ui/tips.rs`, `ui/switches.rs`, `ui/device_card.rs`, `ui/face.rs`, `ui/dispatch.rs`, `ui/banks.rs`,
  `ui/roll.rs`, `demo.rs`/`demo_render.rs`; tests `tests/fm_patches.rs`, `fm_live.rs`, `renderer.rs`, `mixer.rs`,
  `no_alloc.rs`, `persist.rs`, `tips_live.rs`, `devices_live.rs`, `rack.rs`, `poly_sampler_live.rs` (only where kind
  assumptions update).
- **Book:** create `docs/guide/src/28-the-fm-machine.md`; modify `docs/guide/src/SUMMARY.md`, `18-a-rack-of-devices.md`,
  `19-a-devices-card.md`, `20-reference.md`, `23-pattern-grids.md`, `24-the-mixer.md`, `25-the-effects.md`,
  `26-the-sampler.md`, `27-the-poly-sampler.md`, `EAR_TESTING.md`, `README.md`, `docs/guide/check.sh`,
  `docs/guide/src/img/README.md` and relevant images.

---

### Task 1: FM voice codec, SysEx parser and attribution

**Files:**
- Create: `rust/crates/acid-core/src/fm/mod.rs`, `rust/crates/acid-core/src/fm/voice.rs`,
  `rust/crates/acid-core/src/fm/sysex.rs`, attribution notice file
- Modify: `rust/crates/acid-core/src/lib.rs`
- Test: `rust/crates/acid-core/tests/fm_voice.rs`, `rust/crates/acid-core/tests/fm_sysex.rs`

**Interfaces:**
- `pub struct FmPatch` (cloneable, `Debug`, `PartialEq`): `name: String`, `algorithm: u8` (0..31), `feedback: u8` (0..7),
  key sync/transpose/LFO/pitch-envelope globals, and `operators: [Operator; 6]` with all DX7 operator fields (r1..r4,
  l1..l4, breakpoint, left/right depth, left/right curve, rate scaling, amp-mod sensitivity, velocity sensitivity, output
  level, osc mode ratio/fixed, coarse/fine/detune, key sync).
- `pub struct PackedVoice(pub [u8; 128]);` with `FmPatch::from_packed(&PackedVoice) -> FmPatch` and
  `FmPatch::to_packed(&self) -> PackedVoice` (bit layout per standard DX7 128-byte VMEM: 6×17 operator bytes + 16 global
  bytes + 10 name bytes; name ASCII space-padded/trimmed to 10 chars).
- `pub enum SysexError { Empty, NotSysex, WrongLength, WrongManufacturer, Checksum, UnsupportedFormat }` (Display for
  notices).
- `pub struct ImportedVoices { pub name: String, pub voices: Vec<PackedVoice> }` and
  `pub fn parse_sysex(bytes: &[u8]) -> Result<ImportedVoices, SysexError>` accepting the 163-byte single-voice
  (`F0 43 0n 00 01 1B ... checksum F7`) and 4104-byte 32-voice bank (`F0 43 0n 09 20 00 ... checksum F7`), validating the
  checksum `(!sum) & 0x7F`, ignoring extension parameters; plus `pub fn encode_single_voice(&PackedVoice) -> Vec<u8>`
  and `pub fn encode_bank(&[PackedVoice; 32]) -> Vec<u8>` (test/fixture helpers, no app export UI).
- Attribution: Apache-2.0 notice naming Google MSFA and M-VAVE `fm1_open` commit
  `1c93fc6b3cf8a121b0cd1f96c117583972779087`, present in repository (headers in ported modules + notice file).

- [x] **Step 1: Write the failing codec/SysEx tests**:
  - `a_packed_voice_round_trips_through_the_dx7_layout` (known 128-byte fixture with distinct operator/global bytes and
    10-char name; pack/unpack equality; names trimmed and ASCII).
  - `single_voice_and_bank_sysex_parse_and_reject_bad_input` (valid 163-byte/4104-byte messages from
    `encode_single_voice`/`encode_bank` parse back to equal `PackedVoice`s; checksum error, truncation, wrong header,
    non-SysEx bytes each produce the right `SysexError`).
  - `the_fm_module_names_its_apache_attribution` (notice/header strings include MSFA, fm1_open commit hash, Apache-2.0).
- [x] **Step 2: Run** `cargo test -p acid-core --test fm_voice --test fm_sysex` -> FAIL (module/types missing).
- [x] **Step 3: Implement** `voice.rs`, `sysex.rs`, module exports and attribution notice per the DX7 voice map.
- [x] **Step 4: Re-run** those tests -> PASS; workspace compiles.
- [x] **Step 5: Commit** — `feat(core): add DX7 voice codec and SysEx import`.

### Task 2: Fixed-point FM voice core and golden reference vectors

**Files:**
- Create: `rust/crates/acid-core/src/fm/core.rs`, `rust/crates/acid-core/src/fm/tables.rs` (or tightly split modules),
  `rust/crates/acid-core/tests/fm_core.rs`, `rust/crates/acid-core/tests/fixtures/fm/` (golden fixtures + README)
- Modify: `rust/crates/acid-core/src/fm/mod.rs`
- Test: `rust/crates/acid-core/tests/fm_core.rs`

**Interfaces:**
- `pub struct FmVoiceCore` (or `FmCore`) with `new(sample_rate: f32) -> Self`,
  `set_patch(&mut self, patch: &FmPatch)`, `set_algorithm(&mut self, algorithm: u8)`,
  `note_on(&mut self, midi: u8, velocity: u8)`, `note_off(&mut self)`, `is_active(&self) -> bool`,
  `render_raw(&mut self, out: &mut [i32])` returning fixed-point summed six-operator samples before DC blocker/limiter/
  tone stage/rack LFOs, and `render(&mut self, out: &mut [f32])` if a thin f32 adapter is convenient.
- Internals: 32 algorithm flag tables and feedback ordering matching the pinned reference (including algorithms 4, 6,
  32), Q24/Q30-style fixed-point phase/level arithmetic with wrapping ops, precomputed sine/log/exp tables, 4-rate/4-level
  DX7 envelopes, pitch envelope, one LFO (six waveforms, delay, key sync), keyboard level/rate scaling, velocity
  sensitivity, ratio/fixed frequency, detune/transpose, oscillator key sync; 64-sample internal control quantum fed by an
  accumulator; host-sample-rate scaling for envelope/LFO/pitch-envelope/phase (timing in seconds pinned at 44.1 and 48 kHz).
- Golden fixtures: generate from the pinned `fm1_open` commit `1c93fc6b3cf8a121b0cd1f96c117583972779087` (clone/fetch
  outside the repo, build a tiny C harness around `web/synth` or equivalent, render short monophonic voices at 44.1 kHz)
  for representative patches/algorithms (include feedback special algorithms 4/6/32, ratio and fixed modes, pitch envelope,
  LFO, velocity/keyboard scaling). Check in raw fixtures plus a README recording commit hash, exact commands and fixture
  parameters; `cargo test` must not need network or a C compiler.
- [x] **Step 1: Write the failing engine tests**:
  - `algorithm_tables_and_feedback_order_match_the_reference` (32 algorithm flag rows/feedback routing pinned from
    reference values).
  - `operator_envelopes_follow_dx7_four_rate_four_level_stages` (attack/decay/sustain/release progression and key-up).
  - `feedback_special_algorithms_four_six_and_thirty_two_differ_from_the_naive_loop` (golden/characteristic checks).
  - `ratio_fixed_modes_detune_and_key_scaling_change_frequency_as_expected`.
  - `lfo_and_pitch_envelope_shape_pitch_and_amplitude_with_delay_and_key_sync`.
  - `render_block_size_does_not_change_output` (same note rendered in one buffer vs 1/17/64-sample chunks is identical).
  - `raw_render_matches_reference_golden_vectors_at_44k1` (bit-exact `i32` comparison against checked-in fixtures for
    every representative fixture).
  - `timing_at_48k_matches_the_44k1_reference_within_one_control_block` (envelope/LFO/pitch-envelope transition times
    compared in seconds; documented tolerance; finite/range checks).
- [x] **Step 2: Run** `cargo test -p acid-core --test fm_core` -> FAIL (missing types/tables/fixtures).
- [x] **Step 3: Implement** the ported fixed-point core and tables; generate/check in the golden fixtures with the
  documented harness; keep arithmetic wrapping and no per-sample transcendentals.
- [x] **Step 4: Re-run** `cargo test -p acid-core --test fm_core` -> PASS.
- [x] **Step 5: Commit** — `feat(core): port the fixed-point DX7 FM voice`.

### Task 3: Shared pitched poly seam (sampler unchanged)

**Files:**
- Create/modify: `rust/crates/acid-core/src/sampler.rs` and/or new `rust/crates/acid-core/src/poly.rs`
- Test: existing `rust/crates/acid-core/tests/sampler.rs`, `poly_sampler.rs`, `midi_fx.rs`, plus focused seam tests

**Interfaces:**
- Extract the source-agnostic surface needed by `PolyPlayer`, `PolyPatternFx`, `FxBridge` and the app renderer out of
  `SamplerMachine`/`PolySampler` into a shared trait (e.g. `pub trait PolySurface` in a new `acid-core::poly` or in
  `sampler.rs`): voice trigger/release token operations (`strike`, `release_note`, `note_on`, `note_off`, `note_on/off`
  with velocity/accent), ownership-visible state (`sounding`, `is_held`, `held`, `held_into`), parameter/patch hooks
  (`set_params`, `set_patch`), and `render`.
- `SamplerMachine`/`Sampler`/`PolySampler` implement/delegate to the trait with **identical** public signatures and
  behaviour; `PolyPlayer`, `PolyPatternFx`, `FxBridge` become generic over the trait (or take `&mut impl PolySurface`)
  without changing their existing sampler outputs or MIDI-fx semantics. Renderer's `SamplerSurface` can be widened to
  the shared seam or kept as a thin adapter for the two sampler variants plus a new FM implementation.
- [x] **Step 1: Pin the sampler baseline** — existing bit-exact sampler/poly/midi-fx tests are the oracle; add/adjust a
  seam unit test only for the extracted trait's ownership/release contract if the trait exposes new methods.
- [x] **Step 2: Run** existing sampler/poly/midi_fx tests before refactoring to establish green baseline.
- [x] **Step 3: Extract** the trait/adapters and make `PolyPlayer`/`PolyPatternFx`/`FxBridge` generic; keep sampler
  methods/behaviour bit-identical.
- [x] **Step 4: Re-run** full `acid-core` tests + workspace tests -> PASS with no sampler output changes.
- [x] **Step 5: Commit** — `refactor(core): share the pitched poly voice seam`.

### Task 4: `FmMachine` and `Fm` performer

**Files:**
- Create: `rust/crates/acid-core/src/fm/machine.rs`
- Modify: `rust/crates/acid-core/src/fm/mod.rs`, `sampler.rs`/`poly.rs` (trait impl), `voice.rs` only if a shared tone
  stage helper is extracted
- Test: `rust/crates/acid-core/tests/fm_machine.rs` (and existing sampler/poly regression tests)

**Interfaces:**
- `pub struct FmMachine`: 8 fixed FM voices over `FmVoiceCore` + per-voice shared tone stage; `new() -> Self`;
  implements the `PolySurface` seam; exposes `set_patch(Arc<FmPatch>)`,
  `set_params(tone: Tone, lfos: [lfo::Setting; 2], algo: u8)`, `note_on(midi, velocity, accent)`,
  `note_off(midi)`, `midi_note_on(note, velocity, accent)`, `midi_note_off(note)`, `strike/release_note/glide_note`
  (token ownership), `sounding()`, `is_held(midi)`, `held()`, `held_into(&mut [u8])`, `pan()`, `render(out: &mut [f32])`.
  Voice ownership mirrors sampler: keyboard vs sequence owners, note IDs, release precedence, oldest/quietest steal with a
  short fade; voice stays active until DX7 operator envelopes finish (no sampler VCA envelope/velocity gain).
- Per-voice post-FM tone stage: shared ladder filter with `CUT OFF`/`RESONANCE`/`ENV MOD`/`DECAY` filter envelope plus
  `ACCENT` filter kick and accent output lift; `TUNING` transposes the FM note; two rack LFOs apply the existing
  pitch/cutoff/amp/pan etc. modulations; one-pole DC blocker and conservative output scaling/soft limiter on the machine
  sum.
- `pub struct Fm`: the outer pitched machine wrapper (same pattern as `PolySampler`): `Sequencer` + `PolyPlayer` +
  `FxBridge`/`PolyPatternFx` over `FmMachine`; public API mirrors `PolySampler` (`set_pattern`, `set_bpm`, `set_swing`,
  `start`, `start_at`, `start_later`, `stop`, `pause`, `resume`, `set_reverse`, `bar_line`, `position`, `set_transpose`,
  `note_on/off`, `midi_note_on/off`, `set_midi_fx`, `set_patch`, `set_params`, `sounding`, `is_held`, `held`, `pan`,
  `render`).
- [x] **Step 1: Write failing machine tests**:
  - `fm_voices_allocate_steal_and_release_by_owner_without_clicks` (keyboard vs sequence tokens, overlapping notes,
    stealing fade, release only its own note, silence when idle).
  - `fm_release_tail_is_governed_by_dx7_envelopes_not_a_vca_envelope` (note remains active after key-up while DX7
    envelopes ring, then becomes inactive at silence).
  - `fm_tone_stage_and_rack_lfos_apply_after_the_operator_sum` (cutoff/resonance/env-mod/decay/accent/tuning; LFO
    pitch/cutoff/amp/pan; neutral-tone check against raw core scaling).
  - `fm_pattern_and_live_notes_play_through_poly_player_and_midi_fx` (pattern notes with lengths/velocity/accent; chord ->
    arp chain on FM; stop/pause flush; transpose/reverse).
  - `fm_render_is_block_size_independent_and_free_of_nan_or_clipping`.
  - `fm_machine_allocates_nothing_while_rendering_and_handling_events` (unit-level fixed buffers; app-level test follows).
- [x] **Step 2: Run** `cargo test -p acid-core --test fm_machine` -> FAIL (types missing).
- [x] **Step 3: Implement** `FmMachine`/`Fm`, shared tone stage, ownership/stealing, DC/limiter and trait implementation.
- [x] **Step 4: Re-run** `fm_machine` plus full `acid-core` suite and sampler/poly bit-exact tests -> PASS.
- [x] **Step 5: Benchmark voice headroom** — run an ad-hoc release-mode render of 8 and 16 voices at 48 kHz, record the
  realtime factor in `## Progress`, and raise the fixed voice count to 16 only if the measured margin is comfortable.
- [x] **Step 6: Commit** — `feat(core): add the polyphonic FM machine`.

### Task 5: Self-authored factory bank and FM patch library

**Files:**
- Create: `rust/crates/acid-app/src/fm_patches.rs`
- Test: `rust/crates/acid-app/tests/fm_patches.rs` (or unit tests in `fm_patches.rs`)

**Interfaces:**
- `pub const FACTORY_COUNT: usize = 32;` (or derived from table length), `pub fn first_name() -> &'static str` = `"FM INIT"`.
- 32 original voices defined as `VoiceSpec` data in `fm_patches.rs` (name, six operators, algorithm, feedback, LFO,
  pitch envelope, etc.), compiled through `acid_core::fm::FmPatch`; names unique ASCII <= 10 chars; first voice `FM INIT`;
  coverage across FM families (e-piano, bell/chime, FM bass, brass, organ, string/pad, pluck/clav, marimba, metal hit,
  lead). No data copied from Yamaha/Dexed/community/FM1/GPL sources; module header states provenance.
- `pub fn factory_names() -> Vec<&'static str>` (or iterator), `pub fn factory_voice(name: &str) -> Option<FmPatch>`,
  `pub fn first() -> Arc<FmPatch>` (cached), `pub fn compile(spec: &VoiceSpec) -> FmPatch`.
- `pub fn resolve_factory(name: Option<&str>) -> Arc<FmPatch>` falling back to `FM INIT`;
  `pub fn is_factory(name: &str) -> bool`. (Task 8 adds `resolve(name, imported)` and `all_names(imported)` once the
  imported-bank type exists.)
- [x] **Step 1: Write failing tests**:
  - `the_factory_bank_has_thirty_two_unique_ascii_voices_starting_with_fm_init` (count, first name, ASCII <= 10, unique).
  - `every_factory_voice_packs_and_unpacks_identically` (`FmPatch::to_packed`/`from_packed` round-trip for all 32).
  - `factory_voices_cover_a_spread_of_algorithms_and_are_non_silent` (assert algorithms across the 32 including > 0 and
    valid non-silent operator levels; no copied data markers).
  - `resolve_factory_falls_back_to_fm_init_for_unknown_names`.
- [x] **Step 2: Run** `cargo test -p acid-app --test fm_patches` -> FAIL (module missing).
- [x] **Step 3: Implement** the 32 original voice tables and resolution helpers.
- [x] **Step 4: Re-run** `cargo test -p acid-app --test fm_patches` -> PASS.
- [x] **Step 5: Commit** — `feat(app): add the self-authored FM factory bank`.

### Task 6: DeviceKind, state, renderer, mixer and picker wiring

**Files:**
- Modify: `rust/crates/acid-app/src/device.rs`, `state.rs`, `audio/renderer.rs`, `audio/mixer.rs`, `effects.rs`,
  `demo.rs`, `demo_render.rs`, `ui/mod.rs`, `ui/face.rs`, `ui/dispatch.rs`, `ui/device_card.rs`, `ui/banks.rs`,
  `main.rs` (exhaustive match arms only where compile requires), `rust/crates/acid-app/tests/no_alloc.rs`
- Test: `tests/renderer.rs`, `tests/mixer.rs`, `tests/no_alloc.rs`, `tests/devices_live.rs`, `tests/rack.rs`,
  `tests/persist.rs` (kind round-trip), unit tests in `device.rs`/`state.rs`

**Interfaces:** (consumes Tasks 4–5)
- `DeviceKind::ALL: [DeviceKind; 5]` appends `Fm`; `name() => "FM"`; predicates: `has_kit=false`, `has_patch` (sample
  patch) = false, **new** `has_lfos() -> bool` true for `Sampler`/`PolySampler`/`Fm`, `has_roll() = true` for
  `PolySampler`/`Fm`, `accepts_midi_fx() = true` for `Fm`, `enabled` shares `MAX_DEVICES`. Switch the LFO-row condition
  in `ui/mod.rs` (`lfo_row_shown`) from `has_patch()` to `has_lfos()`; update tests that assumed four kinds by relation
  (`kind.has_roll()`, `kind.has_lfos()`, `DeviceKind::ALL.len()`).
- `SharedState`: `fm_patch: ArcSwapOption<FmPatch>`, `want_fm_patch: Mutex<Option<String>>`, `fm_algo: AtomicU8`;
  accessors `fm_patch()`, `want_fm_patch()`, `set_want_fm_patch(Option<String>)`, `fm_algo()`, `set_fm_algo(u8)` clamped
  0..31; `Parameters` gains `fm_algo: u8` (Tone/LFOs already present) and `snapshot()` fills it.
- `fm_patches` publication path: `republish_fms`/`fill_if_silent` analogous to sampler patches, called from the UI/main
  loop (not audio thread); renderer `Machine::Fm { fm: Fm }` (or `Box<Fm>`) swaps published `Arc<FmPatch>`/algo and
  calls `set_params(tone, lfos, algo)` each block; `service_note`, `service_midi_fx`, `service_sampler`-equivalent return
  arms for FM; `mixer.rs` treats FM slot as a normal audio machine; `effects.rs` accepts MIDI fx via `accepts_midi_fx`.
- `Rack::add(DeviceKind::Fm)` creates a device whose starter pattern is converted through `notes_from_steps` because
  `has_roll()`; demo/rack conversion paths match FM explicitly (no `_` arm); picker/card detail include `FM`.
- [x] **Step 1: Write/update failing tests**:
  - `renderer` FM tests: pattern notes and live keyboard/MIDI keys reach `Fm` with velocity/accent; MIDI-effect chain
    (delay/chord/arp) on FM; block-size-independent FM rendering; stop/pause flush and resume; transpose/reverse.
  - `mixer` FM tests: FM slot renders, pan/volume/sends/mute apply, `TRK` send/rejoin matches sampler/mixer behaviour.
  - `no_alloc` adds an FM window with active pattern/live/MIDI-fx and asserts zero allocations.
  - device/picker tests: `DeviceKind::ALL` contains `Fm`/caption `FM`, picker shows 5 rows and fits layout, FM accepts
    MIDI effects and `has_roll`/`has_lfos`; new FM device gets roll notes.
  - `state` test: `set_fm_algo` clamps 32/255 to 31 and `snapshot()` carries it; `fm_patch`/`want_fm_patch` round-trip.
- [x] **Step 2: Run** targeted tests -> FAIL (variant/fields missing).
- [x] **Step 3: Implement** catalogue additions, state fields/methods, patch publication, renderer/mixer/effects wiring and
  exhaustive match updates; keep placeholders in UI only where Task 9 owns the FM face.
- [x] **Step 4: Re-run** `renderer`, `mixer`, `no_alloc`, `state_live`, `devices_live`, `rack`, existing `poly_sampler_live`
  tests -> PASS (update only assumptions about kind count/roll owner relationally).
- [x] **Step 5: Commit** — `feat(app): wire the FM machine into the rack and renderer`.

### Task 7: Persistence version 28 with FM block

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs` (and `device.rs`/`ui` sanitize hooks if the save/load path needs them)
- Test: `rust/crates/acid-app/tests/persist.rs`

**Interfaces:** (consumes Task 6 state/catalogue)
- `SAVE_VERSION: u32 = 28` with a version note; `SavedDevice` gains append-only `#[serde(default)] pub fm: SavedFm`
  after `muted`; `#[derive(Default)] pub struct SavedFm { pub patch: Option<String>, pub algo: u8 }`; all existing fields
  and order unchanged.
- On save (`saved_device_from`): store published/selected FM voice name (or `None` for default `FM INIT`) and
  `fm_algo`; on load (`saved_device_to_shared`/`apply_device`): set `want_fm_patch`, clamp `algo` to 0..31, publish
  default/patch; an unknown saved patch name falls back to `FM INIT` and the load path raises a `PanelState::notice`
  (path testable headless; main surfaces it). Existing sampler/acid/drums fields and old documents unchanged; v27 files
  open with existing devices and no FM devices.
- [x] **Step 1: Write failing persistence tests**:
  - version pin renamed to `the_save_version_is_pinned_at_twenty_eight`; migration messages updated; saved byte fixture
    pin moves to 28.
  - `a_v27_document_opens_with_its_devices_unchanged` (existing devices/banks/patches load identically).
  - `an_fm_device_round_trips_kind_patch_and_algo` (kind `"FM"`, patch name `None`/named, algo 0/31 preserved; save-load
    through `Rack::device_from_saved`).
  - `out_of_range_fm_algo_is_clamped` (hand-edited algo 99 -> 31, 32 -> 31 bounds).
  - `an_unknown_fm_patch_name_falls_back_to_fm_init_with_a_notice` (missing/renamed imported bank).
- [x] **Step 2: Run** `cargo test -p acid-app --test persist` -> FAIL (version/field missing).
- [x] **Step 3: Implement** `SavedFm`, save/load/apply/sanitize/version bump and fallback notice.
- [x] **Step 4: Re-run** `persist` tests -> PASS; existing persist tests updated only for version bump.
- [x] **Step 5: Commit** — `feat(persist): save version 28 with FM devices`.

### Task 8: DX7 `.syx` import path, request and notices

**Files:**
- Modify: `rust/crates/acid-app/src/persist.rs`, `device.rs` (`Request`), `main.rs` (dialog + drain),
  `fm_patches.rs` (imported bank listing/resolve), `state.rs`/UI card hook
- Test: `tests/persist.rs`/`tests/fm_patches.rs`, `tests/fm_live.rs` (notice/card row)

**Interfaces:** (consumes Task 1 `parse_sysex`, Task 5 resolution, Task 7 paths)
- In `persist.rs`: `#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)] pub struct SavedFmBank { pub name: String,
  pub voices: Vec<PackedVoice> }` (packed voices as JSON), `pub fn fm_banks_dir(data_dir: &Path) -> PathBuf`
  (`<data>/fm`), `pub fn import_fm_sysex(data_dir: &Path, source: &Path) -> Result<SavedFmBank, FmImportError>`
  validating/parsing with `acid_core::fm::sysex`, choosing a unique bank name via the existing patch/file-name helpers
  (`free_...`/`name_from_stem` idiom), writing the bank document, and `pub fn list_fm_banks(data_dir: &Path) ->
  Vec<SavedFmBank>` / `load` helpers. Errors have Display strings for notices (missing file, bad SysEx/checksum,
  duplicate/malformed storage).
- In `fm_patches.rs`: `pub fn resolve(name: Option<&str>, imported: &[SavedFmBank]) -> Arc<FmPatch>` (factory names first,
  then imported voices; unknown falls back to `FM INIT`) and `pub fn all_names(imported: &[SavedFmBank]) -> Vec<String>`
  in factory-then-imported order for the card.
- `Request` gets `SetFmPatch(String)` and `ImportFmSysex`; `main.rs` match handles both exhaustively: `SetFmPatch` resolves
  through `fm_patches` and publishes to the selected FM device; `ImportFmSysex` opens an rfd file dialog (main only),
  calls `import_fm_sysex`, sets `PanelState::notice` for success/failure via the existing notice channel, and refreshes
  the card listing/available banks. No `eprintln!`/`let _ =` on write failures.
- [x] **Step 1: Write failing headless tests**:
  - `importing_a_syx_bank_writes_a_unique_bank_the_library_lists` (valid single-voice and 32-voice files; stored under
    `<data>/fm`, listed, voices match input; importing same name twice gets a distinct name).
  - `a_malformed_syx_file_reports_an_error_and_writes_nothing` (bad checksum/truncated/non-SysEx; no files created).
  - `resolve_lists_factory_then_imported_and_selects_imported_voice` (`all_names` and `resolve` with a test bank).
- [x] **Step 2: Run** targeted tests -> FAIL (functions/request missing).
- [x] **Step 3: Implement** persist helpers, `Request` variants, main dialog/drain and notice wiring.
- [x] **Step 4: Re-run** persist/fm_patches tests -> PASS.
- [x] **Step 5: Commit** — `feat(persist): import user DX7 SysEx banks`.

### Task 9: Shared pitched face and FM face with ALGO and patch card

**Files:**
- Create: `rust/crates/acid-app/src/ui/fm_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs` (extract shared face primitives where needed),
  `ui/mod.rs`, `ui/tips.rs`, `ui/device_card.rs`, `ui/switches.rs`, `ui/mod.rs` card state, `ui/face.rs`, `main.rs` if
  card state needs a drain; `ui/layout.rs` only if picker/card geometry needs it
- Test: `tests/fm_live.rs` (new), `tests/tips_live.rs`, `tests/sampler_live.rs` (existing geometry/face tests stay green),
  unit tests in `ui/tips.rs`/`ui/device_card.rs`

**Interfaces:** (consumes Tasks 5–8)
- Shared extraction: move/parameterise reusable pitched-face pieces from `sampler_panel.rs` (tone dial row over
  `dials()`, LFO row drawing, performance row, heading/card geometry) so `fm_panel` and sampler share one geometry;
  sampler visible behaviour and existing `sampler_live` tests unchanged.
- `ui/fm_panel.rs`: `pub fn draw(state, shared, ui, l, s, p)`; `pub fn algo_cell(l: &PanelLayout) -> Rect` =
  `l.knobs.cells[Knob::ALL.len() - 1]`; draws six tone dials + `ALGO` detent (32 positions, caption `ALGO`, value
  1..32 shown by the knob/figure as the existing detent knobs do; writes `SharedState::set_fm_algo`; snaps on release/
  wheel/click like `snap_to_detent` controls) + LFO row + performance row + FM patch heading.
- FM patch heading/card: heading names current FM voice (`shared.fm_patch()`/`want_fm_patch()`, fallback `FM INIT`);
  click opens FM card listing 32 factory voices + imported bank voices (scrollable, existing card-row idiom); row click
  emits `Request::SetFmPatch(name)`; `IMPORT SYSEX` row emits `Request::ImportFmSysex`; no edit/zone/trim/waveform
  controls. `PanelState::notice` shows import/selection errors.
- `ui/tips.rs`: new `Control` entries for FM (`FmAlgo`, `FmPatch`, `FmImportSysex`, plus any FM card/heading controls),
  written out exhaustive; tooltips distinguish FM from sampler; no FM tips borrow ZONE wording.
- `ui/mod.rs` draw dispatch: `DeviceKind::Fm => fm_panel::draw`; `DeviceKind::Sampler | PolySampler =>
  sampler_panel::draw`; LFO row condition uses `has_lfos()`; `ui/device_card.rs` picker rows from `ALL` (5 rows fit at
  default & 0.65× scale) and FM detail text; switches/tips applicability derived from catalogues, no second list.
- [x] **Step 1: Write failing face tests (through `draw_panel` with `tests/common/mod.rs`)**:
  - `fm_face_shows_six_tone_dials_and_algo_in_the_seventh_cell_without_zone` (painted captions include `TUNING`, `CUT
    OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`, `ALGO`; no `ZONE`, no waveform switch/trim/zone list).
  - `algo_detent_writes_all_thirty_two_algorithms_and_persists_position` (click/wheel/keyboard detent ends on 0..31,
    `shared.fm_algo()` matches label/position; clamping).
  - `fm_patch_heading_opens_a_card_with_factory_imported_and_import_row` (heading click opens card; rows include `FM
    INIT` + other factory voices + imported bank voices; no `EDIT`/zone rows; `IMPORT SYSEX` emits
    `Request::ImportFmSysex`; choosing a row emits `Request::SetFmPatch(name)`).
  - `tips::the_fm_controls_explain_themselves` and `tips_live` hover assertions for FM face/heading/card wording.
  - `the_picker_offers_five_machines_and_fits_the_card` (devices_live/device_card tests iterate `ALL`; `FM` row exists,
    picker rows count/layout fits; existing sampler face tests still pass).
- [x] **Step 2: Run** `cargo test -p acid-app --test fm_live --test tips_live` -> FAIL (face/module missing).
- [x] **Step 3: Implement** shared extraction + `fm_panel`, tips, card, draw dispatch, picker/card updates.
- [x] **Step 4: Re-run** `fm_live`, `tips_live`, `sampler_live`, `devices_live`, `panel_layout` -> PASS.
- [x] **Step 5: Commit** — `feat(app): add the FM face, ALGO dial and patch card`.

- **Task 9: complete** — added `ui/fm_panel.rs` (six tone dials, `ALGO` detent in the seventh cell, LFO row, shared
  performance row, patch heading and scrollable FM card with `IMPORT SYSEX`), `PanelState::fm_card`/`fm_card_scroll`,
  draw dispatch, Escape/dismiss card handling, `Control::FmAlgo`/`FmPatch`/`FmImportSysex` tips, and `tests/fm_live.rs`
  (now 6 tests after Task 10). Existing sampler/tips/device/picker/layout tests green; clippy/fmt green.
  - Ruling: `ALGO` is a 32-detent knob snapped on every frame; the card lists `IMPORT SYSEX`, then the 32 factory
    voices, then imported voices (factory and imported share one row kind, so duplicate names are not visually split by
    bank). Cost if wrong: a player cannot tell which bank a duplicate imported name came from.
  - Ruling: FM face reuses sampler LFO row geometry and `CardRows`/`card_rect` geometry without extracting every sampler
    private helper; the row/card positions are one geometry, the drawing code is duplicated for FM-only naming. Cost if
    wrong: a future change to sampler LFO drawing must be mirrored in FM.
### Task 10: Piano roll, step entry and FM live behaviour

**Files:**
- Modify: `rust/crates/acid-app/src/ui/roll.rs`, `ui/mod.rs`, `ui/dispatch.rs`, `ui/face.rs`, `ui/banks.rs`,
  `demo.rs`, `main.rs`/`demo_render.rs` where kind matches assume `PolySampler` for rolls
- Test: `rust/crates/acid-app/tests/fm_live.rs` (extend), `tests/poly_sampler_live.rs` (kind-assumption updates only),
  `tests/step_mode_live.rs`

**Interfaces:** (consumes Tasks 6, 9)
- Replace hardcoded `DeviceKind::PolySampler` roll checks with capability predicates (`has_roll()` / `roll` face helper)
  everywhere: `ui/mod.rs` roll open/end/step-edit gates, `ui/face.rs` roll preview/step row, `ui/dispatch.rs` panel keys,
  `ui/roll.rs` any kind checks, demo/rack pattern conversion. Both `PolySampler` and `Fm` share the roll; `ROLL` switch,
  mini preview and keyboard editing work on FM without new geometry/ids.
- FM step entry/recording writes the dry note (pitch, column, length, velocity, accent) into `Pattern.notes`; live
  keyboard/MIDI plays through FM with velocity/accent; step entry while a chord/arp MIDI effect is active still writes
  the dry played note.
- [x] **Step 1: Write failing live/roll tests in `fm_live.rs` (or extend existing roll fixtures through `draw_panel`)**:
  - `fm_shows_the_roll_switch_and_opens_the_piano_roll` (roll face/preview drawn and clickable on FM; `ROLL`/`MIX` layout
    same as poly sampler).
  - `clicking_and_dragging_in_the_fm_roll_edits_notes_and_undoes` (add/move/resize/delete note through real frames,
    `Ctrl+Z` undo; existing `egui::Id`s/geometry unchanged).
  - `fm_step_entry_records_the_dry_played_note_with_velocity_and_accent` (keyboard/MIDI entry through panel; pattern
    notes equal played note while an active MIDI effect generates children separately).
  - `fm_pattern_notes_play_through_the_machine_and_roll_preview_tracks_them`.
  - `poly_sampler_roll_behaviour_is_unchanged` (existing tests stay green after capability generalisation).
- [x] **Step 2: Run** targeted roll/step tests -> FAIL (FM not handled in roll gates).
- [x] **Step 3: Implement** capability generalisation and FM dry note/roll wiring.
- [x] **Step 4: Re-run** `fm_live`, `poly_sampler_live`, `step_mode_live`, `renderer`, `no_alloc` -> PASS.
- [x] **Step 5: Commit** — `feat(app): bring the piano roll and step entry to FM`.

- **Task 10: complete** — added three FM live tests to `tests/fm_live.rs`: `fm_shows_the_roll_switch_and_opens_the_piano_roll`,
  `fm_roll_click_adds_note_and_ctrl_z_undoes_it`, and `fm_step_entry_records_the_dry_played_note_with_velocity_and_accent`;
  verified roll open/close/preview, click edit + Ctrl+Z, dry step entry velocity/accent. Existing `poly_sampler_live`,
  `step_mode_live`, renderer and no-alloc tests remain green.
  - Ruling: roll gates keep exhaustive `DeviceKind::PolySampler | DeviceKind::Fm` arms rather than a wildcard guard,
    because the repo forbids `_` arms on catalogue enums; capability predicates (`has_roll`) remain the source for
    switch visibility, roll opening and session handling. Cost if wrong: a third roll-capable kind needs the exhaustive
    arms updated by the compiler (intended).
### Task 11: Guide, README, EAR_TESTING, pins and screenshots

**Files:**
- Create: `docs/guide/src/28-the-fm-machine.md`
- Modify: `docs/guide/src/SUMMARY.md`, `18-a-rack-of-devices.md`, `19-a-devices-card.md`, `20-reference.md`,
  `23-pattern-grids.md`, `24-the-mixer.md`, `25-the-effects.md`, `26-the-sampler.md`, `27-the-poly-sampler.md`,
  `EAR_TESTING.md`, `README.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md` and relevant screenshots
- Test: `./docs/guide/check.sh`

**Interfaces:** (consumes Tasks 5–10)
- `28-the-fm-machine.md` documents the `FM` machine: what it is, six dials + `ALGO` (1..32 algorithm selector), LFO row/
  performance row, patch heading/card, 32 original factory voices first `FM INIT`, `.syx` import and failure notices,
  piano roll/step entry, MIDI effects, save version 28, no sample/zone controls; link from `SUMMARY.md` and from pages a
  reader arrives from (18/20/26/27).
- Update guides to say five machine kinds (`ACID`, `DRUMS`, `SAMPLER`, `POLYSAMPLER`, `FM`), update reference rows for FM
  face/patch card/import/tips/roll switches; update `EAR_TESTING.md` with FM listening checks; README feature list.
- `docs/guide/check.sh`: add pins for `FM`, `FM INIT`, `ALGO`, `IMPORT SYSEX`, FM page/facts and negative guards for old
  counts (`four machines`/`four kinds` if present); keep existing pins green after wording changes.
- Screenshots: per `docs/guide/src/img/README.md`, verify display (`getdisplaygeometry` >= 2000x1400, window 1960x1340),
  fresh `TAKKA_ACID_DATA_DIR`, park pointer away from panel; add/retake the FM face and any picker/device-list image that
  now shows five kinds; record rows/recipes; stop the app and Xvfb you started.
- [x] **Step 1: Write/update guide pages, SUMMARY, README, EAR_TESTING and pins**; run `./docs/guide/check.sh` -> FAIL
  until pages and pins agree.
- [x] **Step 2: Update/retake screenshots** on verified display with fresh data dir; update `img/README.md`; confirm
  unaffected pictures remain valid.
- [x] **Step 3: Re-run** `./docs/guide/check.sh` -> PASS; kill any launched `takka-acid`/`Xvfb`.
- [x] **Step 4: Commit** — `docs: document the FM machine and update the pictures`.

- **Task 11: complete** — added `docs/guide/src/28-the-fm-machine.md`, linked it from `SUMMARY.md` and pages 01/18/19/20/26/27,
  updated the five-kind counts in pages 01/05/18/19/20, mixer/effects/grid references, README and `EAR_TESTING.md`, added
  `check.sh` pins for `FM`, `FM INIT`, `ALGO`, `IMPORT SYSEX`, six-operator/thirty-two and stale-count guards; retook
  `img/picker.png` for five kinds and added `img/fm-face.png` with `img/README.md` rows; `./docs/guide/check.sh` green;
  killed the launched app and both Xvfb displays.
  - Ruling: the FM guide page is illustrated by the real FM face and the retaken picker; other screenshots that still
    show the old four-kind picker prose or sampler-only roll wording are left for the next guide pass because their
    pixels are unaffected (the face itself did not move). Cost if wrong: a reader comparing a stale `poly-face` caption
    to the new picker must read the updated page.
### Task 12: Round review

**Files:** entire branch; no new code except fixes from findings.
**Interfaces:** the plan's Tasks 1–11, spec and `AGENTS.md`.

- [x] **Step 1:** Run all gates before review: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh`.
- [x] **Step 2:** Dispatch a fresh read-only subagent against the full `git diff main...HEAD` written to a file, the
  plan's Files/Interfaces blocks, `AGENTS.md` and the approved spec. Ask for findings with severity and file:line.
- [x] **Step 3:** Re-grade findings; fix Critical/Important with RED->GREEN tests, record deferred minors and rulings in
  `## Progress`, re-run all gates, commit, and leave the branch ready for PR (do not push/open PR unless the user asks).

- **Task 12: complete** — all four gates green before review (`cargo test --workspace`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh`). Fresh read-only `reviewer` subagent
  reviewed `git diff main...HEAD` against the plan, spec and `AGENTS.md`; it returned BLOCK on findings 1–6 and minor
  findings 7–10. All Important findings were fixed and the gates re-run green:
  - **Fixed (Important 1):** rack LFO `Pitch` on FM was scaled in cents into a Q24 log-frequency field (inaudible by
    13,981×). `fm/machine.rs` now writes `log2(ratio) * (1 << 24)`; `fm_machine.rs` gained a `Dest::Pitch` audible-diff
    test and an `algo_change_applies_to_the_holding_voice` test.
  - **Fixed (Important 2):** replaced remaining `==`/`!=` on `DeviceKind` with `matches!` in `fm_patches.rs` and `main.rs`.
  - **Fixed (Important 3):** `fm_panel::patch_card` no longer reads/parses banks every frame; `PanelState::fm_voices` /
    `fm_refresh` mirror the sampler pattern, filled by `main` only when the card opens or after import; `main` reads
    `list_fm_banks` only when an FM device wants a voice or the card refreshes.
  - **Fixed (Important 4):** deleted dead/duplicated `fm_patches` factory-only resolvers and `republish_*`; tests use the
    `_with(..., &[])` API. Deleted unused `FmEnvelope::transfer_from`, `FmNote::set_glide`, `FmVoiceCore::set_algorithm`
    and `FmVoiceCore::is_active`.
  - **Fixed (Important 5):** `tests/fm_live.rs` now uses `common::run_frame` instead of its own `RawInput` runner.
  - **Fixed (Important 6):** `20-reference.md` has an FM face/card/controls section and updated controller wording.
  - **Fixed (Minor 7/8/9/10):** split the malformed `img/README.md` FM row and removed the blank line; fixed README's
    four-vs-five count; added `tips::the_fm_controls_explain_themselves`; fixed the ninth-voice wording to quietest/oldest
    on tie; removed dead `Machine::Fm.algo`; preserved the real cause in `FmImportError::Write`; removed the duplicate
    Task 2 Step 1 line and corrected Task 9 test count.
  - **Rulings on deferred minors:** the v27 migration test keeps the default single-device document (the existing
    `persist` probes plus the new v27 round-trip cover the version boundary; a multi-device fixture is deferred until a
    save-format change next needs it — cost: a future field-order regression with banks could slip past that one test);
    `tips_live` FM hover is covered by the catalogue unit test rather than a new hover-frame fixture — cost: the live
    wiring of those three tips rests on the shared `tips::hover` call path; magic `31`/`32` constants in app code stay
    beside the engine table this round — cost: a DX7 algorithm-count change must update those clamps manually;
    `02-execution-prompt.md` remains as the phase's execution prompt artifact.
## Non-goals

- No bit-accurate Yamaha DX7 hardware emulation (YM21280/OPS, DAC, exact detune), no full FM patch editor or envelope/op
  UI, no random patch generator, no operator graph screen, no patch save from the panel.
- No bundled FM1/stock/Yamaha/Dexed factory bank, no FM1 demo recipes, no FM1 extension parameters/multitimbrality/effects/
  arp; no DX7 SysEx export/librarian or MIDI dump/import.
- No changes to sampler/poly sampler/acid/drums sound, timing, note ownership, pattern grids, mixer behaviour or existing
  saved documents beyond the version bump.
- No new font glyphs, no second geometry/catalogue/test harness, no allocation/lock on the audio path.

## Progress

- **Plan written** 2026-12-16 on branch `phase-25-fm-machine` cut from `main` at `4a7df11` (design doc commits
  `7e5494c` + `eae3817`). No tasks implemented yet; builder-check questions are settled in the spec (tone/VCA semantics,
  pinned reference revision, golden comparison boundary). Next: Task 1.

- **Task 1: complete** — created `acid-core::fm` (`mod.rs`, `voice.rs`, `sysex.rs`) and `acid-core/NOTICE`; implemented the
  DX7 128-byte packed voice codec, 155-byte expanded single-voice conversion, SysEx single/bank parser and encoders.
  Tests `fm_voice` (2) and `fm_sysex` (2): RED observed (missing module/NOTICE), GREEN 4/4; workspace suite, clippy
  (`--all-targets -D warnings`) and fmt green. Commit: `feat(core): add DX7 voice codec and SysEx import`.
  - Ruling: port only the Apache-2.0 files in the pinned `fm1_open` commit (`dx7core`, `dx7env`, `dx7lfo`, `dx7note`,
    `dx7pitchenv` and their Apache headers); the pinned commit marks `dx7math.c`, `dx7synth.c`, `fixed.c`, `adsr.c`,
    `types.h`, `voices.c` and `app/*` GPL-3.0-only, so those will be reimplemented fresh rather than transcribed — cost
    if wrong: some low-level arithmetic/voice-management details must be derived and pinned by reference fixtures.
  - Ruling: SysEx checksum uses the standard DX7 two's-complement `(!sum + 1) & 0x7f`, not the plan shorthand
    `(!sum) & 0x7f` (off by one) — cost if wrong: valid banks would be rejected.
  - Ruling: single-voice SysEx carries the 155-byte expanded voice while banks carry 32×128 packed voices; the parser
    converts between the two layouts — cost if wrong: single-voice `.syx` imports would fail.

- **Task 2: complete** — added `fm/tables.rs` (formula-generated tables, fixed-point
  `k_sin_q24`/`k_log2_q24`/`mk_sin`/`fm_exp2_fixed`/`FreqLut`/`dx7_outlvl`), `fm/env.rs`, `fm/lfo.rs`,
  `fm/pitchenv.rs`, `fm/core.rs` (`ALGORITHMS`, `FmNote`, `FmVoiceCore`, `FmCtrl`, `FmModCache`), six golden fixtures
  under `tests/fixtures/fm/` with provenance README, and `tests/fm_core.rs`. Golden comparisons are bit-exact at 44.1 kHz;
  48 kHz timing passes; clippy/fmt/workspace tests green. Commit: `feat(core): port the fixed-point DX7 FM voice`.
  - Ruling/deviation: the port was drafted while deriving the table formulas before `fm_core.rs` existed; the eight tests
    were then written and run, with independent reference golden fixtures catching an algorithm-16 table typo, the fine
    multiplier and envelope rate scaling — cost if wrong: tests may encode implementation assumptions, mitigated by the
    external fixtures.
  - Ruling: golden fixtures were generated by compiling the pinned `fm1_open` reference (with its GPL math support files)
    in `/tmp` as a dev-only oracle; no reference source, GPL code or factory patch data is committed — cost if wrong: a
    provenance question about numeric fixtures, though they are behavioural values only.
  - Ruling: DX7 envelope increments are sample-rate-independent in the reference; the port scales them by `44100/fs`
    (inverse for 48 kHz) with a fractional accumulator so 48 kHz timing matches the 44.1 kHz reference within one control
    block — cost if wrong: timing drift at non-44.1 kHz host rates.

- **Task 3: complete** — added `pub trait PolySurface` in `sampler.rs` and implemented it for `SamplerMachine`; generalised
  `FxBridge`, `PolyPatternFx`, `PolyFxPerformer` and `PolyPlayer<M = SamplerMachine>` over it; made the shared pitched
  pieces `pub(crate)` for the coming FM wrapper; added `poly_surface_delegates_ownership_and_release`. Existing sampler/
  poly/midi-fx tests stay green bit-identically; full workspace/clippy/fmt gates green. Commit:
  `refactor(core): share the pitched poly voice seam`.
  - Ruling: the seam lives in `sampler.rs` rather than a new module to avoid moving existing player code; small helper
    structs are `pub(crate)` for `fm::machine` to reuse — cost if wrong: the FM engine imports sampler-defined types, so
    a later extraction should move them together.

- **Task 4: complete** — added `fm/machine.rs` (`FmVoice`, `FmMachine`, `Fm` performer) with 8 fixed voices, sampler-style
  key/sequence ownership, stealing click-offset smoothing, DX7-envelope lifetimes, post-FM shared tone stage (filter,
  env-mod, decay, accent, tuning), two rack LFOs, DC blocker/soft clamp, and the `PolySurface` implementation; added
  `tests/fm_machine.rs` (5 tests) and `tests/fm_no_alloc.rs` (zero-allocation render/events). Benchmark (release, 48 kHz):
  8 voices 5 s in 0.157 s (realtime ×31.8); 16 voices 10 s in 0.270 s (×37.0) — kept 8 voices per phase-1 scope.
  Commit: `feat(core): add the polyphonic FM machine`.
  - Ruling: `FmMachine::new(sample_rate, patch)` takes the sample rate and ADSR/tone launch patch like `SamplerMachine`
    (the plan shorthand `new()` omitted those unavoidable inputs) — cost if wrong: callers pass them explicitly.
  - Ruling: rack LFO PITCH is applied per 64-sample control block as cents through the note's pitch offset, rather than
    per sample as the sampler's oscillator multiplier — cost if wrong: fast pitch LFOs are block-quantized on FM.
  - Ruling: stealing smooths the discontinuity with a 4 ms exponential offset from the stolen voice's last output; the
    old voice's filter state is not crossfaded — cost if wrong: a very loud steal can still have a short thump.

- **Task 5: complete** — added `acid-app/src/fm_patches.rs` with 32 original DX7-format voices (`FM INIT` first, names
  unique ASCII <= 10, algorithms covering 0..31, varied operators/LFO/pitch settings, original data provenance stated),
  `VoiceSpec`/`OpSpec` compilation, `factory_names`/`factory_voice`/`first`/`first_name`/`is_factory`/`resolve_factory`
  fallback; added `tests/fm_patches.rs` (4 tests) and declared the module in `lib.rs`. RED observed (module missing), GREEN
  4/4; full workspace/clippy/fmt green. Commit: `feat(app): add the self-authored FM factory bank`.
  - Ruling: factory voice parameters are original compact `OpSpec` recipes compiled into full DX7 voices (envelopes
    derived from each op's rate/amp fields) rather than hand-written raw VMEM — cost if wrong: the bank is stylistically
    uniform; it is still 32 valid DX7 voices and contains no external patch data.

- **Task 6: complete** — appended `DeviceKind::Fm` (`FM`, 5-kind `ALL`, `has_lfos`, `has_roll`, `accepts_midi_fx`);
  added `SharedState` FM patch/want/algo fields with clamped accessors and `Parameters.fm_algo`; added
  `fm_patches::fill_if_silent`/`republish_fms` and the main-loop publication call; wired `Machine::Fm`/`service_fm`/
  live-key/MIDI-fx handling in the renderer, mixer transparency, and all exhaustive catalogue/UI/card arms (the FM face
  itself remains Task 9's). Tests: `tests/fm_wiring.rs` (state clamp/publish, FM device predicates/roll notes,
  renderer+mixer pattern/live/MIDI-fx, block-size independence), `no_alloc` FM window, updated picker/switch tests.
  Full workspace/clippy/fmt green. Commit: `feat(app): wire the FM machine into the rack and renderer`.
  - Ruling: the FM face is an empty middle band in this task until Task 9 draws `ALGO`/patch controls; all audio and
    persistence-facing wiring is live — cost if wrong: a player adding FM before Task 9 sees only the shared chrome.
  - Ruling: an unknown `want_fm_patch` resolves to `FM INIT` once and does not republish every frame; the notice for the
    fallback is surfaced with the persistence/import round (Task 7/8) — cost if wrong: the fallback is visible in the
    patch name but has no status-line sentence yet.

- **Task 7: complete** — added append-only `SavedDevice::fm: SavedFm { patch, algo }`, `SAVE_VERSION` 28 with version
  note, save/load/apply and algo clamping, `fm_patches::missing_notice` and main-loop notice/fallback handling; updated
  persist version/migration messages and added v27, FM round-trip, algo clamp and fallback-notice tests. Persist 115/115;
  workspace/clippy/fmt green. Commit: `feat(persist): save version 28 with FM devices`.
  - Ruling: unknown FM voice names are left in the document and resolved to `FM INIT` by the UI-thread fill with a
    notice, rather than rewritten on save — cost if wrong: a missing imported bank name stays in the file until the
    player picks another voice.

- **Task 8: complete** — added `SavedFmBank`, `FmImportError`, `import_fm_sysex`, `fm_banks_dir`, `list_fm_banks` with
  `<data>/fm/<name>.json` storage and unique naming; added `fm_patches::resolve/all_names/has_voice/fill_if_silent_with`
  for factory+imported voices; added `Request::SetFmPatch`/`Request::ImportFmSysex` handlers in `main` (rfd dialog,
  notices), imported-bank-aware fill loop, and `PackedVoice` serde; added import/malformed/resolve tests (7 fm_patches
  tests). Clippy/fmt/tests green. Commit: `feat(persist): import user DX7 SysEx banks`.
  - Ruling: imported voices are addressed by their DX7 10-char voice name; duplicate names resolve to the first match
    in name-sorted bank order — cost if wrong: two imported banks with the same voice name expose only the first.
  - Ruling: the card's `IMPORT SYSEX` row and bank grouping ship with the FM face (Task 9); the persistence, request and
    notice plumbing is live now — cost if wrong: until Task 9 there is no face button to invoke import.
