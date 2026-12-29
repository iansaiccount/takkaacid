# Plan 01 — CORGY: a Korg M1-style PCM workstation voice

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of the task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** add the eleventh device kind `CORGY` — a functional M1 AI-synthesis engine with single/double programs,
16/8-voice polyphony, non-resonant VDF, 6-stage VDF/VDA EGs, pitch EG and pitch/VDF MGs, a curated shared-shape
face, a self-authored `TakkaCorgy` 32-program starter bank, a hybrid CC0 + self-authored 48-multisound sample bank,
`IMPORT SYSEX` for M1 program/all-program/all-data dumps, the save-file half (`SAVE_VERSION` 58), tests and guide.

**Architecture:** a new `acid-core::corgy` module owns the packed 143-byte M1 program + 7-in-8 SysEx codec, the
48-entry `Multisound` catalogue and M1 slot mapping, and the functional AI voice machine reusing `PolyPlayer`/
`PolySurface` and `sampler::Zone`. `acid-app` gains `DeviceKind::Corgy`, its state/renderer/persist/bank wiring,
`corgy_samples` (hybrid CC0 + procedural samples), `corgy_patches` (`TakkaCorgy`), `corgy_banks`, `corgy_knobs`,
`ui/corgy_panel` over the shared face primitives, the shared patch card adapter, and the import seam. No new MIDI
learn targets or templates.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live tests (`tests/*_live.rs`), mdBook guide
and the screenshot recipe.

**Spec:** [`docs/superpowers/specs/2026-12-29-corgy-design.md`](../../docs/superpowers/specs/2026-12-29-corgy-design.md).
Research: Korg M1 Owner/Service Manual, SOS AI Synthesis / M1 reviews, MAME `korgm1.cpp` (BSD-3), Patchwork (MIT,
parameter/SysEx reference). Bank provenance: `corgy_banks/CREDITS.md`.

## Global Constraints

- **Accuracy Option A:** functional float AI synthesis at the engine sample rate; M1 program layout and SysEx
  codec as the patch model; no bit-accurate TG/VDF chip emulation, no Korg ROM data and no Korg factory programs.
  Record Patchwork (MIT) and MAME (BSD-3) references in `rust/crates/acid-core/NOTICE`.
- **Names:** device caption `CORGY`; neutral product captions; Korg/M1 names only in compatibility/provenance prose
  (guide, CREDITS, file-dialog/import help) with a non-affiliation disclaimer. No 303 `Knob` catalogue or 303 tone
  stage on the CORGY face/engine; no RESONANCE control (the real M1 VDF has none).
- **Catalogue rules:** one catalogue per control kind, `ALL`/`index`/`from_index` derived, no `_` arms on catalogue
  enums, no `==` on catalogue enums, one field mapping per control, no hand-kept position lists, no new test harness.
- **SysEx:** Korg `0x42`, M1 family `0x19`; accept 0x40 program dump (143 raw -> 164 packed, 170 on wire), 0x4C
  all-program dump (100 programs), and 0x50 all-data dump (extract standard-layout 100 programs); 7-in-8 packing;
  reject other manufacturers/functions/lengths/bad packing; raw bytes for untouched fields round-trip exactly.
  Never bundle `/home/ian/Downloads/1491.syx` or any Korg factory/ROM data, and never use it as a committed fixture.
- **Samples:** only self-authored synthesised PCM or clearly licensed CC0 recordings already in `kits/samples` /
  `kits/808`; every source/licence in `corgy_banks/CREDITS.md`; no new downloads required.
- **Face:** curated shared shape — tone row (six dials + `MODE` selector), shared `ADSR` box as VDA macro over both
  oscillators, `OSC` box (`OSC 1`/`OSC 2`/`INTERVAL` pickers + `MONO`/`HOLD` keys), `MOD` box (`OCT 1`/`OCT 2`
  pickers + `DETUNE` dial + `P SYNC`/`V SYNC` keys). Deep EGs, MG freq/delay/waveform, EG switches, OSC2 delay,
  aftertouch/joystick and effects are patch-only. Tooltips/help ASCII, distinct titles; no font glyphs.
- **Builder-check rulings (recorded):** shared `ADSR` seeds from OSC1 VDA EG (`CorgyPatch::amp_env()`); while the
  box equals that seed both oscillators play their native 6-stage VDA EGs, moving any ADSR dial overrides both
  oscillators' VDA until another voice is loaded, and a moved box survives save/load (`fill_if_silent_with`
  preserves the device's already-applied `amp_env`, no new persisted amp field). Drums-mode raw programs preserve
  their byte and play as single-oscillator OSC1 in the engine (documented limitation).
- **MIDI learn:** deferred — no new `PerformanceTarget` variants or shipped template rows for CORGY controls; the
  shared `ADSR` box keeps its existing device-scoped `AmpEnv` target. Ask the player after the synth is built.
- **Save file:** `SavedDevice.corgy` appended after `ceazy`; `SAVE_VERSION` 57 -> 58 with doc-comment note, no
  legacy aliases; `tests/persist.rs` pins updated.
- **Gates after every code task** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; from the repo root when the guide
  moves: `./docs/guide/check.sh`. Kill every app/Xvfb you start (`pkill -x takka-acid`; exact Xvfb PID).

## Review Focus

1. **Byte fidelity and SysEx:** every imported program round-trips parse -> encode byte-for-byte; 0x40, 0x4C and
   synthetic 0x50 parse; wrong manufacturer/format/length/bad packing rejected; no Korg factory bytes/names or
   `/1491.syx` in the tree or committed fixtures.
2. **Voice behaviour:** single 16 / double 8 voices with stealing; two oscillators, detune/interval/octave/delay
   start; non-resonant VDF cutoff/EG/key tracks/velocity; 6-stage VDA EG; pitch EG; both MGs including delay/key
   sync/osc enables; mono/hold; shared ADSR seed vs moved override and save/load; no allocations in render.
3. **Face and catalogue discipline:** every face control maps one field and reads/writes what its caption says; no
   RESONANCE; exhaustive `DeviceKind`/`SavedDevice` arms; one catalogue per control; no new learn targets/templates;
   shared card reused with no second browser.
4. **Samples/provenance:** every multisound audible and covers 0..=127; every source is self-authored or CC0 and in
   `CREDITS.md`; `TakkaCorgy` has 32 distinct <=10-char ASCII names with `CORGY INIT` first and original data;
   imported names unique and never overwrite.
5. **Plumbing/docs:** `SAVE_VERSION` 58 and pins updated; 11-kind picker and 7 chord-generating faces; guide page,
   reference, `check.sh` pins and fresh screenshot updated; no owned `takka-acid`/`Xvfb` left running.

## Files and Interfaces

- **acid-core:** `src/corgy/{mod,program,sysex,multisound,machine}.rs` (+ engine helper as needed); `src/lib.rs`;
  `NOTICE`; tests `tests/corgy_program.rs`, `tests/corgy_sysex.rs`, `tests/corgy_machine.rs`,
  `tests/corgy_no_alloc.rs`. Produces `PROGRAM_LEN`, `PackedCorgyProgram`, `CorgyPatch`, `OscMode`, `Octave`,
  `MgWave`, `Oscillator`, `Multisound`, `CorgyBank`, `SampleZone`/`Zone` reuse, `Corgy`, `CorgyMachine`,
  `SysexError`, `ImportedCorgyPrograms`, `parse_sysex`, `encode_single`, `encode_all`, `pack`, `unpack`,
  `default_patch`.
- **acid-app:** new `src/corgy_patches.rs`, `src/corgy_samples.rs`, `src/corgy_banks.rs`, `src/corgy_knobs.rs`,
  `src/ui/corgy_panel.rs`, `corgy_banks/CREDITS.md`; modified `src/device.rs`, `src/state.rs`,
  `src/audio/renderer.rs`, `src/persist.rs`, `src/main.rs`, `src/lib.rs`,
  `src/ui/{mod,face,dispatch,tips,device_card,switches,banks,actions,row_perform,pattern_box,random_box,roll}.rs`,
  `src/midi/performance.rs` (compile arms only), `src/demo_render.rs`/`record.rs`/`sample_stretch_control.rs`/
  `chopper_stretch.rs`/`stretch_quality.rs`/`stretch_quality.rs` as exhaustive arms require; tests
  `tests/corgy_patches.rs`, `tests/corgy_banks.rs`, `tests/corgy_live.rs`, and version/kind-count updates in
  existing tests.
- **Guide:** `docs/guide/src/38-the-corgy.md`, `img/corgy-face.png`; `SUMMARY.md`, `20-reference.md`,
  `img/README.md`, `check.sh`, `18-a-rack-of-devices.md` and any kind/face-count pages.
- **Shared patterns:** `ceazy` round files (`ceazy_patches`, `ceazy_banks`, `ceazy_knobs`, `ui/ceazy_panel`,
  `persist` SavedCeazy/import seam, `renderer` Machine/Machine::of/service/PolyKeys, `sampler_patches`/`kits`
  sample decoding); `tests/common/mod.rs` live harness.

---

### Task 1: CORGY program model, multisound catalogue and SysEx codec (acid-core)

**Files:** Create `rust/crates/acid-core/src/corgy/mod.rs`, `program.rs`, `sysex.rs`, `multisound.rs`; Modify
`rust/crates/acid-core/src/lib.rs`; Tests `rust/crates/acid-core/tests/corgy_program.rs`,
`tests/corgy_sysex.rs`.

**Interfaces:** Produces `pub const PROGRAM_LEN: usize = 143`; `pub struct PackedCorgyProgram(pub [u8; 143])`
(Copy/Clone/Debug/PartialEq/Eq/Default, serde like `PackedCeazyVoice`); `pub struct CorgyPatch { pub name: String,
/* packed bytes */ }` with `from_packed`, `to_packed`, `default_patch()`, `amp_env() -> AmpEnvSettings`, display
name access; enums `OscMode { Single, Double }`, `Octave { Down16, Normal8, Up4 }`, `MgWave { Triangle, SawUp,
SawDown, Square }`, `Oscillator { One, Two }`, each `ALL`/`index`/`from_index`/`name`; `Multisound` (48 variants,
`ALL`/`index`/`from_index`/`name`/`m1_slot`, `for_m1_slot(u8)`), exact variants/slots pinned:
  `APiano(0), EPiano1(1), EPiano2(2), Organ1(5), Organ2(6), MagicOrgan(7), Guitar1(8), Sitar1(11), ABass(13),
  PickBass(14), Fretless(16), SynthBass1(17), Vibes(19), Bell(20), Tubular(21), Karimba(23), SynMallet(25),
  Flute(26), PanFlute(27), Voices(29), Choir(30), Strings(31), Brass1(32), Brass2(33), TenorSax(34), KotoTrem(39),
  DwgsPiano(80), DwgsBass(83), DwgsBell(85), SquareWave(89), SawWave(91), Pulse25(93), Kick(41), Snare(42), Rim(43),
  Clap(44), ClosedHat(46), OpenHat(47), TomLow(48), TomMid(49), TomHigh(50), Crash(51), Ride(52), Cowbell(54),
  CongaLow(56), CongaHigh(58), Clave(60), Shaker(61)`;
typed accessors/setters for name, osc mode, assign mono/hold, OSC1/OSC2 multisound slot/octave/interval/detune/
delay, pitch MG/VDF MG flags/freq/delay/intensity, per-`Oscillator` pitch EG, VDF (cutoff, kbd center, cutoff kbd
track, EG intensity, EG time kbd track/vel sens, EG intensity vel sens), VDF EG 8 fields, VDA (level, kbd center,
kbd track intensity, velocity sens, EG time kbd track/vel sens), VDA EG 7 fields, EG switches; raw preservation of
aftertouch/joystick/effects bytes; `SysexError` (`Empty`, `NotSysex`, `WrongManufacturer`, `NotM1`,
`UnsupportedFormat`, `WrongLength`, `BadPacking`, `AllDataLayout` as needed); `ImportedCorgyPrograms { programs:
Vec<PackedCorgyProgram> }`; `parse_sysex(&[u8]) -> Result<ImportedCorgyPrograms, SysexError>`;
`encode_single(&PackedCorgyProgram) -> [u8; 170]`; `encode_all(&[PackedCorgyProgram]) -> Vec<u8>`;
`pack`/`unpack` 7-in-8 helpers.

- [x] **Step 1: Failing tests.** `tests/corgy_program.rs`: init/default patch name `CORGY INIT`; every documented
  M1 offset/range setter/getter (including signed levels and both voices); a pinned synthetic 143-byte program
  round-trips raw bytes through typed getters/setters with untouched bytes unchanged; all 48 `Multisound` names
  distinct ASCII, slots unique, `for_m1_slot` exact for every variant slot and returns a valid variant for all
  0..=127; `amp_env()` maps OSC1 VDA EG fields. `tests/corgy_sysex.rs`: 7-in-8 pack/unpack round-trip; 0x40
  program dump (170 bytes) parse/encode; 0x4C 100-program dump (16,350 bytes) parse/encode; synthetic 0x50 all-data
  dump with the standard preamble/sections extracts the 100 programs at the layout offset; concatenated messages;
  reject non-Korg/wrong manufacturer (Roland 0x41, Yamaha 0x43), wrong length, truncated, bad packing, unsupported
  function, malformed all-data layout. Never use Korg factory bytes/fixtures. Run tests — FAIL.
- [x] **Step 2: Implement** the 143-byte offset map, typed accessors/setters, `CorgyPatch`, `Multisound` catalogue
  and mapping, 7-in-8 helpers and message parsers/encoders. Preserve raw bytes exactly; set only owned fields;
  names use 10 ASCII bytes with space padding and readable trimming. Record Patchwork/MAME reference in `NOTICE`.
- [x] **Step 3: Run tests** — PASS; `cargo test -p acid-core` green.
- [x] **Step 4: Commit** — `feat(core): CORGY M1 program model and SysEx codec`.

### Task 2: CORGY AI synthesis engine and poly machine (acid-core)

**Files:** Create `rust/crates/acid-core/src/corgy/{engine.rs,machine.rs}` (or split helpers); Modify
`corgy/mod.rs`, `src/lib.rs`; Tests `tests/corgy_machine.rs`, `tests/corgy_no_alloc.rs`.

**Interfaces:** Produces `SampleZone`/use `acid_core::sampler::Zone`, `CorgyBank {
new(multisounds: [Vec<Zone>; Multisound::ALL.len()]) -> Self, zones(&self, Multisound) -> &[Zone] }` with
`Send + Sync`; `CorgyMachine`/`Corgy` exposing the CEAZY machine surface: `new(sample_rate, patch: Arc<CorgyPatch>,
bank: Arc<CorgyBank>)`, `set_patch`, `set_bank`, `set_amp_env(AmpEnvSettings)`, `set_pattern`,
`set_pattern_at_bar`, `set_reverse`, `set_transpose`, `start/start_later/pause/resume/stop/position/bar_line/
is_reverse`, `midi_note_on/off`, `note_on/off`, `panic`, `note_off_all`, `sounding`, `pan` (0.0), `set_midi_fx`,
`render`, `render_stereo`, `held_into`, `strike`, `release_note`, `token_active`, and `impl PolySurface`.

- [x] **Step 1: Failing tests.** `tests/corgy_machine.rs`: single mode 16 notes vs double 8 notes with
  quietest/oldest stealing and `sounding` counts; two oscillators sound in double with detune/interval/octave
  shifting pitch (FFT/zero-crossing/rms bins); OSC2 delay start delays the second oscillator; non-resonant VDF
  cutoff lowers high-frequency energy, VDF EG sweeps cutoff, keyboard track/velocity change brightness; VDA EG
  shapes amplitude, attack/sustain/release; shared `set_amp_env` equal to seed plays native 6-stage VDA EG while a
  moved override changes both oscillators; pitch MG vibrato warps pitch, VDF MG modulates brightness, delay/key
  sync/osc enables behave; mono assignment last-note and hold keeps notes after note-off; render finite non-zero
  audio, silent when idle/after panic; drums-mode raw byte falls back to single oscillator. `tests/corgy_no_alloc.rs`
  following `ceazy_no_alloc.rs` (allocation counter around blocked rendering, no lock). Run tests — FAIL.
- [x] **Step 2: Implement** engine: sample playback (zones, interpolation, loop), pitch generation, non-resonant
  2-pole LPF, 6-stage VDF/VDA envelopes, pitch EG, pitch/VDF MGs with delay/key sync/osc enables, velocity and
  keyboard tracking, OSC2 delay start, mono/hold, single 16 / double 8 allocation/stealing, shared ADSR override
  semantics, no allocations in render. Reuse `PolyPlayer`/`PolySurface` for the rack wrapper.
- [x] **Step 3: Run tests** — PASS; `cargo test -p acid-core` green.
- [x] **Step 4: Commit** — `feat(core): CORGY AI synthesis engine and poly machine`.

### Task 3: Self-authored starter bank, sample bank and bank catalogue (acid-app)

**Files:** Create `rust/crates/acid-app/src/corgy_patches.rs`, `src/corgy_samples.rs`, `src/corgy_banks.rs`,
`src/corgy_banks/CREDITS.md`; Modify `src/lib.rs`, `src/persist.rs` (only the `SavedCorgyBank` struct, no
save-version change yet), maybe `src/sampler_patches.rs`/`src/kits.rs` only if exposing reused CC0 bytes; Tests
`tests/corgy_patches.rs`, `tests/corgy_banks.rs`.

**Interfaces:** Produces `corgy_samples::{bank(rate: f32) -> Arc<acid_core::corgy::CorgyBank>, fill_bank(shared:
&SharedState, rate: f32) -> bool}`; `corgy_patches::{CORGY_COUNT = 32, takka_names() -> Vec<&'static str>,
is_takka, takka_voice(name) -> Option<CorgyPatch>, takka_first_name, takka_first() -> Arc<CorgyPatch>}`;
`corgy_banks::{CORGY_BANK = "corgy", TAKKA_TITLE = "TakkaCorgy", CorgyVoice, takka_bank, banks, resolve,
has_voice, missing_notice_with, imported_voice_names(&[PackedCorgyProgram]) -> Vec<String>,
fill_if_silent_with}`; `persist::SavedCorgyBank { name: String, voices: Vec<PackedCorgyProgram> }`.
`banks(&[])` has `TakkaCorgy` + imported user banks; imported voice display names use sanitised unique program
names with `VOICE nn` fallback.

- [x] **Step 1: Failing tests.** `tests/corgy_patches.rs`: 32 distinct <=10-char ASCII names, `CORGY INIT` first,
  `HOUSE ORG`, `PIANO STAB`, `STARFIELD` present; every program compiles to `CorgyPatch` in M1 layout with valid
  mapped multisound slots/ranges and bytes-name equal to display name; original data (no Korg factory byte
  signatures). `tests/corgy_banks.rs`: 48 multisounds compile at 44.1k and 48k, every one has zones covering MIDI
  0..=127 and renders non-silent at C4; all CC0 sources/self-authored statement and non-affiliation present in
  `CREDITS.md`; banks list/order/resolve/missing-notice/imported unique names and dedupe; `SavedCorgyBank` serde
  round-trip. Run tests — FAIL.
- [x] **Step 2: Implement** `corgy_samples` (reuse existing CC0 `sampler_patches::POOL` recordings and the CC0 808
  kit samples through a new `kits::factory_voice_bytes`; procedural self-authored PCM waves for the remaining
  multisounds; loop/root/key ranges), `TakkaCorgy` 32 original programs in the 143-byte layout, `corgy_banks`
  catalogue/resolve/imported naming, `SavedCorgyBank`, `corgy_banks/CREDITS.md` (self-authored samples and CC0
  VCSL/Sonic Pi attribution + source URLs, no Korg ROM/factory data, Korg/M1 trademark disclaimer). Task 3 ruling:
  `SharedState` has no CORGY fields until Task 4, so `corgy_banks::fill_if_silent_with` and
  `corgy_samples::fill_bank(shared, rate)` are deferred to Task 4; Task 3 exports `corgy_samples::bank(rate)`, the
  `corgy_banks` catalogue and the `TakkaCorgy` helpers, with no state accessors.
- [x] **Step 3: Run gates** from `rust/`: nextest, clippy, fmt check green.
- [x] **Step 4: Update Progress** and commit — `feat(app): CORGY starter bank, sample bank and catalogue`.

### Task 4: `DeviceKind::Corgy`, state, renderer and save file (acid-app)

**Files:** Modify `src/corgy_banks.rs` (wire if needed), `src/device.rs`, `src/state.rs`,
`src/audio/renderer.rs`, `src/persist.rs` (`SavedCorgy`, `SAVE_VERSION = 58`, apply/save/sanitise),
`src/main.rs`, `src/lib.rs`, and every exhaustive `DeviceKind` match (`ui/*`, `midi/performance.rs`,
`demo_render.rs`, `record.rs`, `sample_stretch_control.rs`, `chopper_stretch.rs`, `stretch_quality.rs`, …);
Tests update `tests/persist.rs`, kind-count/device tests, `tests/corgy_banks.rs` fill/seed/moved-env.

**Interfaces:** Produces `DeviceKind::Corgy` (`ALL: [DeviceKind; 11]`, caption `CORGY`, `has_kit`/`has_patch`/
`has_sample` false, `has_roll: true`, `roll_face: RollFace::Chords`, `has_lfos: false`, `accepts_midi_fx: true`,
`patch_folder: None`); `SharedState::{corgy_patch, want_corgy_patch, corgy_voice, set_want_corgy_patch,
set_corgy_patch, edit_corgy, corgy_bank, set_corgy_bank}`; `Machine::Corgy { corgy, patch, bank }` +
`service_corgy` (set_patch, set_bank on pointer change, set_amp_env) + `impl PolyKeys for Corgy`;
`persist::{SavedCorgy { patch: Option<String>, bank: String }, default "corgy", apply/save/sanitise,
SAVE_VERSION = 58}`; fresh CORGY seeds `amp_env` from `corgy_patches::takka_first().amp_env()`; main calls
`corgy_samples::fill_bank` wherever sampler/replayer samples are filled/reloaded on rate change and calls
`corgy_banks::fill_if_silent_with` in the bank fill loop.

- [x] **Step 1: Failing tests.** Persist tests pin `SAVE_VERSION = 58`, `SavedDevice` field `corgy` appended after
  `ceazy`, save/load round-trip, fresh CORGY `amp_env` equals `CORGY INIT`'s `amp_env()`, `fill_if_silent_with`
  preserves a moved `amp_env`; picker/device tests expect eleven kinds; bank fill when rate arrives. Run tests —
  FAIL.
- [x] **Step 2: Implement** `DeviceKind::Corgy` and every exhaustive arm, state fields/seed/accessors/edit helper,
  renderer `Machine::Corgy`/`service_corgy`/`PolyKeys`, `SavedCorgy` + version bump + apply/save/sanitise, main
  fill/bank resolution/rate reload, and explicit minimal interim face/selector arms (no fake face controls) until
  Task 5 replaces them.
- [x] **Step 3: Run gates** from `rust/`: nextest, clippy, fmt check; fix all existing enum/count/persist pins.
- [x] **Step 4: Update Progress** and commit — `feat(app): CORGY device kind and save half`.

### Task 5: Curated CORGY face, knob catalogue, tips and patch card (acid-app)

**Files:** Create `src/corgy_knobs.rs`, `src/ui/corgy_panel.rs`; Modify `src/device.rs` (`Request::SetCorgyPatch`,
`Request::ImportCorgySysex`), `src/ui/{mod,face,dispatch,tips,device_card,switches,banks,actions,row_perform,
pattern_box,random_box,roll}.rs`, `src/main.rs`, `src/state.rs` if needed, `src/midi/performance.rs` compile arms
only; Tests `tests/corgy_live.rs` and existing face/learn/picker tests.

**Interfaces:** Produces `CorgyKnob` catalogue (7 dials: tone `Cutoff`, `VdfEg`, `KeyTrack`, `VelSens`, `PitchMg`,
`VdfMg`; `MOD` box `Detune`; `ALL`/`index`/`from_index`/`group`/`caption`/`read`/`publish`/`value_text`);
`CorgyPicker` catalogue (`Mode` tone selector; `Osc1`, `Osc2`, `Interval` in `OSC` box; `Oct1`, `Oct2` in `MOD`
box; `ALL`/`index`/`from_index`/`group`/`caption`/`slot`/`count`/`value_index`/`well_text`/`value_text`/`step`);
`CorgyKey` catalogue (`Mono`, `Hold` in `OSC` box; `PitchSync`, `VdfSync` in `MOD` box; `ALL`/`index`/
`from_index`/`group`/`caption`/`read`/`publish`); `ui/corgy_panel::{MODE_SELECTOR_ID = "corgy-mode", ... cell
helpers, draw, patch_card, CardAnswer::{Play(CorgyVoice), ImportSysex}}`; tips `Control::{CorgyMode, CorgyOsc1,
CorgyOsc2, CorgyInterval, CorgyOct1, CorgyOct2, CorgyDetune, CorgyMono, CorgyHold, CorgyPitchSync, CorgyVdfSync,
CorgyPatch, CorgyBank, CorgyImportSysex, ...}` + `Control::for_corgy_knob`; egui ids `("corgy-knob", slot)`,
`("corgy-key", index)`, `"corgy-mode"`; `Request::SetCorgyPatch(CorgyVoice)` / `Request::ImportCorgySysex`; main
resolves/publishes `set_corgy_patch`; `ui/mod.rs` maps card answers to requests (ImportSysex handled as in CEAZY).
No new `PerformanceTarget` variants; shared `row_env` keeps `AmpEnv`.

- [x] **Step 1: Failing tests.** `tests/corgy_live.rs` through `tests/common/mod.rs`: picker lists eleven kinds
  ending `CORGY`; face paints all captions (`CUTOFF`, `VDF EG`, `KEY TRACK`, `VEL SENS`, `P MG INT`, `V MG INT`,
  `MODE`, `OSC`, `MOD`, `ADSR`, `OSC 1`, `OSC 2`, `INTERVAL`, `MONO`, `HOLD`, `OCT 1`, `OCT 2`, `DETUNE`, `P SYNC`,
  `V SYNC`); each dial publishes its OSC1/patch field; `MODE` steps SINGLE/DOUBLE; `OSC 1`/`OSC 2` pickers step
  and wrap multisounds; `INTERVAL` steps -12..+12 and wraps; `OCT 1`/`OCT 2` step 16'/8'/4'; `DETUNE` quantises
  -50..+50; `MONO`/`HOLD`/`P SYNC`/`V SYNC` toggle the right bits; shared ADSR seeds from loaded voice and moving
  overrides both oscillators' VDA while another voice reload restores seed; heading opens `CORGY PATCH` card showing
  `BANK: TakkaCorgy`; clicking a voice emits `SetCorgyPatch`; `IMPORT SYSEX` emits `ImportCorgySysex`; no new learn
  target labels or template rows mention CORGY controls. Unit tests for catalogue order/captions/mappings and tips
  distinct ASCII titles. Run — FAIL.
- [x] **Step 2: Implement** catalogues, tips, face drawing over shared primitives, heading, patch-card adapter and
  request handling; replace Task 4 interim arms; wire every face match/selector id; update existing picker/face/
  learn-highlight expectations for the eleventh kind and seventh chord face.
- [x] **Step 3: Run gates** — nextest, clippy, fmt check green.
- [x] **Step 4: Update Progress** and commit — `feat(ui): CORGY curated face and patch browser`.

### Task 6: CORGY SysEx import and user banks (acid-app)

**Files:** Modify `src/persist.rs` (`SavedCorgyBank`, `CorgyImportError`, `corgy_banks_dir`,
`import_corgy_sysex`, `list_corgy_banks`), `src/device.rs` (`Request::ImportCorgySysex`), `src/main.rs` (file
dialog filter, import handler, notices, bank refresh), `src/ui/corgy_panel.rs`/`ui/mod.rs` if not completed in
Task 5; Tests `tests/corgy_banks.rs` (import round-trip/non-overwrite/name sanitising/cross-format reject/listing
order/0x40/0x4C/synthetic 0x50), `tests/corgy_live.rs` (imported bank appears in card), `tests/persist.rs` seam.

**Interfaces:** Produces `CorgyImportError { Read, Parsed(SysexError), Name, Write }` with Display;
`corgy_banks_dir(data_dir) -> `<data>/corgy`; `import_corgy_sysex(data_dir, source) -> Result<SavedCorgyBank,
CorgyImportError>` (atomic write, unique bank name beside taken, never overwrite, accepts 0x40 / 0x4C / 0x50 and
concatenated messages, rejects other manufacturers/formats, names from program bytes with unique fallback);
`list_corgy_banks(data_dir) -> Vec<SavedCorgyBank>` sorted by name; `Request::ImportCorgySysex`; main uses
`corgy_banks::banks(&list_corgy_banks(&dir))` and shows `imported N CORGY voices from <bank>`.

- [x] **Step 1: Failing tests** for import success (synthetic 0x40, 0x4C, 0x50 built from our own test programs),
  taken-name landing (`name 2`), wrong-format/wrong-manufacturer rejection leaving no file, list order, imported
  names from program bytes with duplicate/empty fallback, card showing imported bank and resolving its voice; run
  — FAIL. Do not commit bytes/names from `/1491.syx` or any factory data.
- [x] **Step 2: Implement** persist import/list/error/dir, Request variant, main dialog/drain/refresh/notice; wire
  the card adapter to list imported banks.
- [x] **Step 3: Run gates** — nextest, clippy, fmt check green.
- [x] **Step 4: Update Progress** and commit — `feat(app): import M1 SysEx banks for CORGY`.

### Task 7: Guide page, reference, pins and screenshot (docs)

**Files:** Create `docs/guide/src/38-the-corgy.md`, `docs/guide/src/img/corgy-face.png`; Modify
`docs/guide/src/SUMMARY.md`, `20-reference.md`, `img/README.md`, `docs/guide/check.sh`, `18-a-rack-of-devices.md`,
and any current guide page that enumerates chord-generating faces or the kind count; update plan Progress.

**Interfaces:** Guide page documents CORGY's curated controls (`CUTOFF`, `VDF EG`, `KEY TRACK`, `VEL SENS`,
`P MG INT`, `V MG INT`, `MODE`, shared `ADSR` macro, `OSC` box `OSC 1`/`OSC 2`/`INTERVAL`/`MONO`/`HOLD`, `MOD` box
`OCT 1`/`OCT 2`/`DETUNE`/`P SYNC`/`V SYNC`), patch-only deep parameters, single/double 16/8 voices, non-resonant
VDF, 6-stage EGs, 2 MGs, `TakkaCorgy` 32 original programs incl. `HOUSE ORG`/`PIANO STAB`/`STARFIELD`, the hybrid
self-authored + CC0 sample bank with CREDITS/provenance and Korg/M1 non-affiliation disclaimer, `IMPORT SYSEX`
(0x40/0x4C/0x50, 7-in-8 packing, program names/unique fallback, no factory data bundled), and notes MIDI learn
for CORGY controls is deferred. Reference updates eleventh kind/description; chord-face wording and `check.sh` pins
move from six to seven faces (`CORGY` added); positive/gone pins for CORGY/TakkaCorgy/bank/import/provenance facts.
Screenshot via the fresh-Xvfb recipe (`TAKKA_ACID_DATA_DIR` fresh, verify display `2000 1400` and window
`1960x1340`, select CORGY via picker, park pointer, wait notices clear, capture uncropped, kill exact app/Xvfb
PIDs, leave none running); add `img/README.md` row + picture-session line.

- [x] **Step 1: Write the page and update cross-references/reference/pins.** Build the app if needed for the
  screenshot; run `./docs/guide/check.sh` — FAIL until pins/page/picture exist, then implement until green.
- [x] **Step 2: Take the fresh screenshot** with the documented recipe, verify geometry, add metadata row, re-run
  `./docs/guide/check.sh` — green. Confirm no owned `takka-acid` or `Xvfb` remains.
- [x] **Step 3: Commit** — `docs(guide): document CORGY`.

### Task 8: Branch review, fixes and pull request

**Files:** any file findings require; this plan's `## Progress`.

- [x] **Step 1: Review.** Dispatch a fresh read-only strong-tier reviewer with the design's and this plan's
  Files/Interfaces blocks and the branch diff against `main` (`ecf073df` baseline). It reports; it does not edit.
- [x] **Step 2: Act on findings.** Fix every Critical/Important finding and every executable Minor; record
  dispositions in Progress; run `graphify update .`; re-run all gates and the guide check.
- [x] **Step 3: Commit, push and open the PR** (never push to `main`) after gates are green; record PR URL in
  Progress; confirm no owned `takka-acid`/`Xvfb` remains.

## Non-goals

- No Korg ROM samples, ROM/firmware dumps, factory program/combo dumps, or bundling `/home/ian/Downloads/1491.syx`.
- No bit-accurate TG/VDF/MDE chip emulation, no Burr-Brown DAC modelling, no Korg-branded UI.
- No combis, 8-timbre multitimbral parts, drum mode/kits, M1 sequencer, or M1 internal effects DSP.
- No live aftertouch/joystick modulation, no M1 SysEx export or live MIDI dump/request.
- No CORGY-specific MIDI learn targets or shipped template changes this round.
- No per-parameter patch editor beyond the curated face and SysEx import.

## Progress

- [x] Plan written (2026-12-29). Player rulings: CORGY neutral name; self-authored `TakkaCorgy` + hybrid CC0 +
  self-authored sample bank; single/double programs + 6-stage EGs + MGs + program SysEx import (0x40/0x4C/0x50),
  deferring combis/drum mode/sequencer/internal FX; MIDI learn deferred. `/home/ian/Downloads/1491.syx` checked:
  valid Korg M1 All Data Dump (0x50) containing Korg factory preload data (combi/program names match M1preld, no
  licence on SysexDB #1491); not bundled/committed, import seam supports player-supplied all-data dumps instead.
- [x] Task 1 — core program model + SysEx codec (tests/corgy_program.rs + tests/corgy_sysex.rs, 22 tests;
  `cargo nextest run --workspace`, clippy and fmt check green)
- [x] Task 2 — core AI engine + poly machine (tests/corgy_machine.rs + tests/corgy_no_alloc.rs, 17 tests: 16 engine
  tests covering 16/8-voice pools and stealing, two oscillators octave/interval/detune/delay, non-resonant VDF
  cutoff/EG/key-track/velocity, 6-stage VDA EG, shared ADSR seed vs override, pitch/VDF MG delay/key-sync/osc enables,
  mono/hold, drums fallback and the `Corgy` wrapper; no-alloc test; `cargo nextest run --workspace` (3023 passed),
  clippy and fmt check green)
- [x] Task 3 — starter bank + sample bank + catalogue (tests/corgy_patches.rs + tests/corgy_banks.rs, 12 tests:
  32 original `TakkaCorgy` programs incl. `HOUSE ORG`/`PIANO STAB`/`STARFIELD`; 48-multisound hybrid CC0 + procedural
  bank compiling at 44.1k/48k, covering 0..=127 and non-silent at C4; imported name sanitising/fallback/dedupe;
  resolve/missing notices; `SavedCorgyBank` JSON round-trip; CREDITS provenance/disclaimer. Ruling: `fill_if_silent_with`
  and `fill_bank` deferred to Task 4 because `SharedState` has no CORGY fields yet. `cargo nextest run --workspace`
  (3035 passed, 1 skipped), clippy and fmt check green; `kits::factory_voice_bytes` added to expose the CC0 808 bytes
  without repeating paths)
- [x] Task 4 — device kind/state/renderer/save file (`DeviceKind::Corgy` appended after CEAZY, 11 kinds, chord face;
  `SharedState` CORGY patch/voice/bank fields and accessors with `CORGY INIT` amp_env seed; `Machine::Corgy` +
  `service_corgy` + `PolyKeys`; `SavedCorgy`, `SAVE_VERSION` 58, apply/save/sanitise; `corgy_samples::fill_bank` and
  `corgy_banks::fill_if_silent_with` wired in `main`; interim Corgy face/selector arms; persist/bank/kind-count tests
  updated, new CORGY round-trip/moved-env/bank-fill tests; `cargo nextest run --workspace` (3043 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` green)
- [x] Task 5 — curated face + patch card (`CorgyKnob`/`CorgyPicker`/`CorgyKey` catalogues with one field mapping per dial, signed/ct value text, stable picker ids; `ui/corgy_panel` draws the six tone dials + `MODE` selector, shared `ADSR` box, `OSC` and `MOD` boxes, patch heading and shared card; CORGY tips with distinct ASCII titles and control mappings; `Request::SetCorgyPatch`/`ImportCorgySysex`; `main` resolves/publishes the picked voice with missing-voice notice. Ruling/placeholder: `ImportCorgySysex` is an explicit no-op arm in `main` until Task 6 wires the file dialog and import seam. Tests: `tests/corgy_live.rs` 15 live tests covering the eleventh picker row, captions, seven dial fields, MODE/OSC/INTERVAL/OCT pickers and wraps, DETUNE range, MONO/HOLD/P SYNC/V SYNC, shared ADSR seed/override/reload, heading/card/play/import requests, card bank fallback, hover values, inert controls during LEARN and no CORGY learn template rows; unit tests in `corgy_knobs`/`corgy_panel`/`tips`; existing face/box tests updated for the CORGY heading. `cargo nextest run --workspace` (3076 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` green)
- [x] Task 6 — SysEx import + user banks (`persist`: `CorgyImportError`, `corgy_banks_dir` `<data>/corgy`,
  `import_corgy_sysex` atomic unique-name write, `list_corgy_banks` sorted by name; `main`: `Request::ImportCorgySysex`
  opens the `.syx` dialog, imports, refreshes the card and notices `imported N CORGY voices from <bank>`, and
  `list_corgy_banks` feeds fill/resolve/card refresh/`SetCorgyPatch`; `corgy_banks` naming reused unchanged; tests in
  `tests/corgy_banks.rs` (0x40, 0x4C 100-program, synthetic standard-layout 0x50 from own programs, concatenated
  messages, taken-name `MY LEAD 2` non-overwrite, foreign/malformed/bad-packing rejection with no file, list order,
  program-byte names with empty/duplicate fallback and dedupe, raw bytes preserved) and `tests/corgy_live.rs` (imported
  bank in card and resolves); uncommitted local check of 1491.syx yields 100 programs; `cargo nextest run --workspace`
  (3080 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` green)
- [x] Task 7 — guide/reference/pins/screenshot (`docs/guide/src/38-the-corgy.md` added with CORGY's face, patch-only deep parameters, single/double 16/8 voices, non-resonant VDF, 6-stage EGs, pitch/VDF MGs, `TakkaCorgy`, hybrid sample-bank provenance/CREDITS and non-affiliation disclaimer, `IMPORT SYSEX` (0x40/0x4C/0x50, 7-in-8, unique fallback names), save version 58 and deferred MIDI learn; `SUMMARY.md`, `01-what-it-is.md`, `02-install.md`, `04-the-face.md`, `05-the-three-cards.md`, `10-performance-row.md`, `14-midi.md`, `18-a-rack-of-devices.md`, `20-reference.md`, `23-pattern-grids.md`, `25-the-effects.md`, `27-the-poly-sampler.md`, `29-performance-templates.md`, `35-the-re-player.md` updated for the eleventh kind and seven chord faces; `check.sh` pins moved 10->11 kinds and six->seven chord faces with CORGY positive/gone guards; fresh `Xvfb :710` session on empty `/tmp/takka-guide-64-corgy` (`getdisplaygeometry` `2000 1400`, window `1960x1340`) retook `img/picker.png` (eleven rows ending `CORGY`) and added `img/corgy-face.png` at 980,904, pointer parked, uncropped; `img/README.md` rows and picture-session line updated; app PID 2619058 and Xvfb PID 2619025 killed, no owned process remains; `./docs/guide/check.sh` green; `cargo nextest run --workspace` (3080 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` and `cargo fmt --check` green)
- [x] Task 8 — review, fixes, PR. Branch review (read-only reviewer, diff vs `main` `ecf073df`) findings and
  dispositions:
  - P1 `engine.rs` `CorVoice::set_override` (`set_amp_env`) resurrected a released voice and sustained forever when
    any ADSR dial moved during its release tail; fixed to gate the override on only while held (`owner.is_some()`),
    letting a released voice's native tail finish and never retriggering an already-active override release.
    Regression test `amp_env_move_during_release_does_not_resurrect_the_voice` (confirmed failing pre-fix).
  - P1 `engine.rs` `CorVoice::apply_patch` (`set_patch`) retriggered un-gated OSC2 when a releasing single-mode voice
    switched to DOUBLE, leaving it stuck audible; fixed to retrigger OSC2 only when held (`owner.is_some()`) and leave
    it disabled for a released voice. Regression test `switching_to_double_during_a_release_does_not_retrigger_osc2`
    (confirmed failing pre-fix).
  - P1 missing behavioural tests: added `pitch_eg_bends_pitch_with_intensity` (non-zero intensity up/down vs control),
    `eg_time_switches_speed_and_slow_the_vda_attack` (velocity and keyboard switches shortening/lengthening), and
    `set_patch_retunes_a_held_voice`; the regressions also exercise `CorgyMachine::set_patch`/`set_amp_env`. No
    deferral needed.
  - P2 duplicated same-face-box `(Group, Group)` mapping: added `Group::same` in `corgy_knobs.rs`; `CorgyPicker::slot`
    and `ui/corgy_panel.rs` call it, and the local `belongs` helper was removed.
  - P2 misleading test comment in `tests/corgy_program.rs`: the test now snapshots the packed program and asserts the
    other oscillator's 40-byte block is unchanged after every edit.
  - P2 import tooltip `Control::CorgyImportSysex` now adds the ASCII non-affiliation disclaimer ("independent and not
    affiliated with Korg"); the guide already carried the disclaimer, so no guide wording sync was needed.
  - Reviewer process note: gates are to be rerun after acting on findings. Re-ran `cargo nextest run --workspace`
    (3085 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and
    `./docs/guide/check.sh` (all green); `graphify update .` run (no tracked graph changes). Commit
    `fix(corgy): address branch review findings`; branch pushed and PR opened at
    https://github.com/iansaiccount/takkaacid/pull/113 (working tree clean; no owned `takka-acid`/`Xvfb` processes remain).
- [x] Docs follow-up: added Korg's M1 Factory Preload page link
  (<https://www.korg.com/us/support/download/software/1/139/3374/>, `M1_Preload.zip`) and loading instructions
  (download/unzip, `CORGY PATCH` -> `IMPORT SYSEX`, local user bank in `<data>/corgy`) to `38-the-corgy.md` and
  `corgy_banks/CREDITS.md`, with Korg's Software Licensing Agreement terms (original-purchaser non-exclusive use on
  Korg product(s) and/or a single computer by one person at a time; redistribution/modification restrictions;
  data-file derivative-work carve-out; not bundled/redistributed by takka-acid); `check.sh` pins added; guide check
  green. Committed and pushed to PR #113.
