# Plan 01 — CEAZY: a CZ-101 style phase-distortion machine

> **For agentic workers:** AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this
> plan's `## Progress` at the end of the task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** add the tenth device kind `CEAZY` — a functional phase-distortion engine with two lines, eight waveforms,
eight-step envelopes and the curated shared-shape face, a self-authored `TakkaCeazy` starter bank with `RAVE ORGAN`,
the ten categorised SynthLib banks, `IMPORT SYSEX`, the save-file half (`SAVE_VERSION` 57), tests and guide.

**Architecture:** a new `acid-core::ceazy` module holds the packed 128-byte voice + SysEx codec and the
functional PD engine (cosine-table phase remap, windows/resonance, 8-step envelopes, 2-line/4-or-8-voice
machine reusing `PolyPlayer`/`PolySurface`). `acid-app` gains `DeviceKind::Ceazy`, its state/renderer/persist/bank
wiring, `ceazy_knobs`/`ui/ceazy_panel` over the shared face primitives, the shared patch card adapter, and the
import seam. No new MIDI learn targets or templates.

**Tech Stack:** Rust workspace (`acid-core`, `acid-app`), egui/eframe live tests (`tests/*_live.rs`), mdBook guide
and the screenshot recipe.

**Spec:** [`docs/superpowers/specs/2026-12-28-ceazy-design.md`](../../docs/superpowers/specs/2026-12-28-ceazy-design.md).
Research: `.superpowers/cz101-research.md`; bank provenance: `ceazy_banks/CREDITS.md`.

## Global Constraints

- **Accuracy Option A:** functional float phase distortion at the output sample rate, using the manual and
  MAME's BSD-3 `upd933.cpp` behaviour/tables as numeric reference only. No bit-accurate chip stream, no Casio ROM
  data, no GPL code (`pdsynth`, `cosmo-pd`); add MAME attribution to `rust/crates/acid-core/NOTICE`.
- **Names:** device caption `CEAZY`; neutral product captions; Casio CZ-101/CZ-101/CZ-1000 names only in
  compatibility/provenance prose (guide, CREDITS, file-dialog/import help). No 303 `Knob` catalogue or 303 tone
  stage on the CEAZY face/engine; no filter/chorus/velocity/aftertouch/key split.
- **Catalogue rules:** one catalogue per control kind, `ALL`/`index`/`from_index` derived, no `_` arms on catalogue
  enums, no `==` on catalogue enums, one field mapping per control, no hand-kept position lists, no new test harness.
- **SysEx:** manufacturer `0x44`, 264-byte dump-to-CZ and 263-byte dump-from-CZ accepted, 128 logical bytes =
  256 nibble bytes (low then high), no checksum, banks are concatenated single-voice messages; never cross-parse
  Roland/Yamaha formats. Raw bytes round-trip exactly for every voice (all 232 SynthLib patches).
- **Face:** curated shared shape — tone row (six dials + `LINE` selector), shared `ADSR` DCA macro box, `WAVE` box
  (3 dials + `RING`/`NOISE` keys), `DETUNE` box (3 dials + `DOWN`/`UP` keys). Deep 8-step envelopes and second
  waveform/window are patch-only. Tooltips/help ASCII, distinct titles; no font glyphs.
- **Builder-check rulings (recorded in the design):**
  - `DCA KEY`/`DCW KEY` read/write the active line: line 2 when `LineSelect::Two`, otherwise line 1 (paired modes
    edit line 1; line 2 key-follow stays patch-only).
  - `amp_env()` seeds the shared box from line 1's DCA envelope; while the box equals that seed both lines play
    their own full 8-step DCA envelopes; moving an ADSR dial applies the ADSR-shaped override to both lines' DCA
    envelopes until another voice is loaded.
  - A fresh CEAZY device seeds `amp_env` from `CEAZY INIT`'s `amp_env()`; `set_ceazy_patch` seeds on pick;
    `fill_if_silent_with` resolving a saved voice preserves the device's already-applied `amp_env` so a moved
    box survives save/load without adding a `SavedCeazy` field or changing other machines' load path.
  - `RING`/`NOISE` always read/write modulation bits and never auto-switch `LINE`; bits are stored but audible
    only in `1+1'`/`1+2'`, as tooltip/guide say.
- **MIDI learn:** deferred — no new `PerformanceTarget` variants or shipped template rows for Ceazy controls; the
  shared `ADSR` box keeps its existing device-scoped `AmpEnv` target. Ask the player after the synth is built.
- **Banks:** `TakkaCeazy` is 32 original voices written for takka-acid (`CEAZY INIT` first, `RAVE ORGAN` modelled
  on CZ-101 preset #6 `ELEC. ORGAN`); the 10 SynthLib banks ship under the recorded owner-directed documented
  exception in `ceazy_banks/CREDITS.md` (source URL + contributor per voice); no SynthLib bytes inside `TakkaCeazy`.
- **Save file:** `SavedDevice.ceazy` appended after `random`; `SAVE_VERSION` 56 → 57 with doc-comment note, no
  legacy aliases; `tests/persist.rs` pins updated.
- **Gates after every code task** from `rust/`: `cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; from the repo root when the guide
  moves: `./docs/guide/check.sh`. Kill every app/Xvfb you start (`pkill -x takka-acid`; exact Xvfb PID).

## Review Focus

1. **Per-line semantics and ADSR preservation:** key-follow dials edit only the active line; an imported voice's
   two 8-step DCA envelopes both play unchanged until an ADSR dial moves; moving the box overrides both lines and
   survives save/load; a fresh device's box equals `CEAZY INIT`'s seed from frame one. Raw bytes for untouched
   fields must round-trip exactly.
2. **SysEx integrity:** every one of the 232 SynthLib voices round-trips through parse→encode byte-for-byte; 263-
   and 264-byte messages both parse; concatenated banks parse; truncated/wrong-nibble/other-manufacturer input is
   rejected; user imports land beside a taken name and never overwrite.
3. **Engine & face correctness:** all 8 documented waveforms distinct and audible; 8 single-line vs 4 paired voices
   with voice stealing; ring/noise only audible in paired modes; detune/vibrato/key-follow behave; no allocation on
   the render path; no 303 tone stage/captions; every face control maps one field and the `LINE`/`WAVE`/`RING`/
   `NOISE`/`DOWN`/`UP` controls write/read what they say; shared patch card reused with no second browser; no
   MIDI-learn targets/templates added for Ceazy controls.
4. **Catalogue/plumbing discipline:** every `DeviceKind` match has an explicit `Ceazy` arm (no `_`/fallback lies);
   one catalogue per control; no brand names in new UI captions beyond compatibility/provenance prose; `SAVE_VERSION`
   is 57 and old pins updated only where the format/kind-count changes.
5. **Banks/provenance/guide:** `TakkaCeazy` contains 32 original voices including `CEAZY INIT` and `RAVE ORGAN`;
   all 11 built-in banks parse with matching `.names` counts and `METAL BASS 1` is in `Bass`; `CREDITS.md` records
   SynthLib/contributors/exception; guide page/reference/pins/screenshot updated, including the chord-face count.

## Files and Interfaces

- **acid-core:** `src/ceazy/{mod,patch,sysex,env,pd,vibrato,machine}.rs`; `src/lib.rs`; `NOTICE`; tests
  `tests/ceazy_voice.rs`, `tests/ceazy_sysex.rs`, `tests/ceazy_machine.rs`, `tests/ceazy_no_alloc.rs`.
  Produces `CeazyPatch`, `PackedCeazyVoice`, `Waveform`, `LineSelect`, `Modulation`, `VibratoWave`, `Step`,
  `StepEnvelope`, `Ceazy`, `CeazyMachine`, `SysexError`, `ImportedCeazyVoices`, `parse_sysex`,
  `encode_single_voice`, `encode_bank`, `default_patch`.
- **acid-app:** new `src/ceazy_patches.rs`, `src/ceazy_banks.rs`, `src/ceazy_knobs.rs`, `src/ui/ceazy_panel.rs`,
  `ceazy_banks/{*.syx,*.names,CREDITS.md}`; modified `src/device.rs`, `src/state.rs`, `src/audio/renderer.rs`,
  `src/persist.rs`, `src/main.rs`, `src/lib.rs`, `src/ui/{mod,face,dispatch,tips,device_card,switches,banks}.rs`,
  `src/midi/performance.rs` (compile arms only), `src/demo_render.rs`/`record.rs` as exhaustive arms require;
  tests `tests/ceazy_patches.rs`, `tests/ceazy_banks.rs`, `tests/ceazy_live.rs`, version/kind-count updates in
  existing tests.
- **Guide:** `docs/guide/src/37-the-ceazy.md`, `img/ceazy-face.png`; `SUMMARY.md`, `20-reference.md`,
  `img/README.md`, `check.sh` and any chord-face/RANDOM wording pages.
- **Shared patterns:** `junior_banks.rs`/`texzy_banks.rs` (catalogue/resolve/fill/import), `junior_knobs.rs` +
  `ui/junior_panel.rs` (catalogue/face/card), `junior_patches.rs`/`texzy_patches.rs` (starter bank), `persist.rs`
  (`SavedJunior`/`SavedTexzy`, import seam), `state.rs` (`*_patch`/`want_*`/`*_voice`, `set_*_patch`), renderer
  `Machine` + `service_*`, `ui/patch_card.rs` (shared browser), `ui/tips.rs` (`Control`, `for_*_knob`),
  `tests/common/mod.rs` (live harness).

---

### Task 1: CEAZY patch model and SysEx codec (acid-core)

**Files:** Create `rust/crates/acid-core/src/ceazy/mod.rs`, `patch.rs`, `sysex.rs`; Modify `rust/crates/acid-core/src/lib.rs`; Tests `rust/crates/acid-core/tests/ceazy_voice.rs`, `tests/ceazy_sysex.rs`.

**Interfaces:** Produces `pub const PATCH_LEN: usize = 128`; `pub struct PackedCeazyVoice(pub [u8; 128])`
(Copy/Clone/Debug/PartialEq/Eq/Default, serde bytes optional feature like `PackedJuniorVoice`);
`pub struct CeazyPatch { /* raw bytes + name source of truth */ pub name: String }` with `from_packed`, `to_packed`,
`default_patch()`, typed accessors/setters for line select, octave, detune (direction/oct/note/fine), vibrato
(wave/delay/rate/depth), line 1/2 waveform (first/second, modulation/window fields), DCA/DCW key follow, DCA/DCW/DCO
8-step envelopes/end/sustain, and `amp_env() -> AmpEnvSettings`; enums `LineSelect`, `Modulation`, `VibratoWave`,
`Waveform` (8 documented waves, `ALL`/`index`/`from_index`/`name`); `SysexError` variants
`Empty`/`NotSysex`/`WrongLength`/`WrongManufacturer`/`UnsupportedFormat`/`Nibble`; `ImportedCeazyVoices { voices:
Vec<PackedCeazyVoice> }`; `parse_sysex(&[u8]) -> Result<ImportedCeazyVoices, SysexError>`;
`encode_single_voice(&PackedCeazyVoice) -> [u8; 264]`; `encode_bank(&[PackedCeazyVoice]) -> Vec<u8>`.

- [x] **Step 1: Failing tests.** Write `tests/ceazy_voice.rs` with the real `METAL_BASS_1.syx` bytes (264-byte
  fixture pinned as a test constant with source comment: synthlib.com patch `cz-metal-bass-1-cz-1000`, contributor
  Neutrikk) asserting the documented parameter sheet: `LineSelect::OnePlusTwo`, octave `+1`, detune direction down,
  oct/semitone/fine `1/0/2`, triangle vibrato with zero delay/rate/depth, line 1 Double Sine, key follows 8/6,
  waveform pair Line 2 Pulse + Square, and the pinned envelope step values; assert `to_packed()` equals the fixture
  bytes. Write `tests/ceazy_sysex.rs` for 264-byte and 263-byte forms, a concatenated two-voice bank, nibble
  decode/encode, rejection of non-`F0`/wrong manufacturer (Roland/Yamaha)/wrong length/nibble > `0x0f`, and
  `default_patch()` name `CEAZY INIT`. Run `cargo test -p acid-core --test ceazy_voice --test ceazy_sysex` — FAIL.
- [x] **Step 2: Pin and implement the codec.** Write the 128-byte offset map and rate/level/vibrato/detune/key-
  follow tables in `patch.rs`/`sysex.rs` from the fetched specs/MAME record; implement nibble unpack/pack, message
  framing (accept 263 `0x30` and 264 `0x20`, canonical encode uses `0x20` slot `0x60`), raw-preserving patch
  accessors/setters, and `amp_env()` (line 1 DCA projection per builder-check ruling).
- [x] **Step 3: Run tests** — PASS; `cargo test -p acid-core` green.
- [x] **Step 4: Commit** — `feat(core): CZ-101 voice format and SysEx codec for CEAZY`.

### Task 2: CEAZY phase-distortion engine and poly machine (acid-core)

**Files:** Create `rust/crates/acid-core/src/ceazy/env.rs`, `pd.rs`, `vibrato.rs`, `machine.rs`; Modify
`ceazy/mod.rs`, `src/lib.rs`, `NOTICE`; Tests `tests/ceazy_machine.rs`, `tests/ceazy_no_alloc.rs`.

**Interfaces:** Produces `StepEnvelope`/`Step` (8 rate/level steps, sustain/end/direction, DCO units),
PD oscillator/window/resonance types, vibrato, and `Ceazy`/`CeazyMachine` exposing the same machine surface as
`Junior` (`new(sample_rate, Arc<CeazyPatch>)`, `set_patch`, `set_amp_env(AmpEnvSettings)`, `set_params`,
`set_transpose`, patterns/transport, `midi_note_on/off`, `note_on/off`, `panic`, `render`, `render_stereo`,
`sounding`, `pan`, `set_midi_fx`). `NOTICE` records MAME `upd933.cpp` BSD-3 attribution.

- [x] **Step 1: Failing tests.** Write `tests/ceazy_machine.rs`: 8 single-line notes vs 4 paired notes with
  stealing/sounding counts; all 8 waveform spectra distinct (DFT/rms bins, no silent wave); DCW 0 vs 99 spectrum
  difference; each envelope holds at its sustain point and releases after key-off to its end step, key-follow
  shortens; detune changes line-1'/2' pitch; vibrato warps pitch; ring/noise modulation active only in paired
  modes; `set_amp_env` == seed plays the original 8-step DCA envelope, moved override changes both lines; render
  produces finite non-zero audio and silent output when idle/after panic. Write `tests/ceazy_no_alloc.rs` following
  the `junior_no_alloc.rs` pattern (allocation counter around blocked rendering, no lock). Run tests — FAIL.
- [x] **Step 2: Implement the engine.** `env.rs` 8-step rate/level engine (sustain/end/direction/units/key
  follow), `pd.rs` cosine phase-remap waves + windows/resonances + two-waveform pairing + DCW clamp, deterministic
  noise/ring, `vibrato.rs` 4 shapes with delay/rate/depth; `machine.rs` 8 voice slots / paired 4-note line modes,
  `PolyPlayer`/`PolySurface` reuse, DCA macro override semantics, no allocations in render. Record MAME attribution.
- [x] **Step 3: Run tests** — PASS; `cargo test -p acid-core` green.
- [x] **Step 4: Commit** — `feat(core): CEAZY phase-distortion engine and two-line machine`.

### Task 3a: Self-authored starter bank and bundled bank catalogue (acid-app)

**Files:** Create `rust/crates/acid-app/src/ceazy_patches.rs`, `src/ceazy_banks.rs`; add the
`ceazy_banks/{bass,lead,organ,keys-pluck,bells-mallets,pads-strings,brass-horns,drums-percussion,sound-fx,user-misc}.{syx,names}`
and `CREDITS.md` files (already present untracked); Modify `src/lib.rs`, `src/persist.rs` (only the
`SavedCeazyBank` struct, no save-version change yet); Tests `tests/ceazy_patches.rs`, `tests/ceazy_banks.rs`.

**Interfaces:** Produces `ceazy_patches::{CEAZY_COUNT = 32, takka_names, is_takka, takka_voice, takka_first_name,
takka_first}`; `ceazy_banks::{CEAZY_BANK = "ceazy", TAKKA_TITLE = "TakkaCeazy", CeazyVoice, takka_bank, banks,
resolve, has_voice, missing_notice_with, imported_voice_name}`; `persist::SavedCeazyBank { name: String, voices:
Vec<PackedCeazyVoice> }` (serde, no version move). `fill_if_silent_with` comes in Task 3b once state fields exist.

- [x] **Step 1: Failing tests.** `tests/ceazy_patches.rs`: 32 distinct ASCII names, `CEAZY INIT` first, `RAVE
  ORGAN` present, every voice compiles to a `CeazyPatch` and is original data; `tests/ceazy_banks.rs`: `banks(&[])`
  has 11 built-ins in order (`TakkaCeazy` + 10 named banks) with exact voice counts (32, 70, 22, 3, 10, 10, 11, 2,
  39, 55, 10), every bank parses and the 232 SynthLib voices round-trip raw bytes, names count equals voices,
  `METAL BASS 1` is in `Bass`, `CREDITS.md` mentions SynthLib and the documented exception, resolve/missing-notice
  behaviour and imported `VOICE nn` names. Run tests — FAIL.
- [x] **Step 2: Implement** the 32-voice original `TakkaCeazy` bank (including `CEAZY INIT`, `RAVE ORGAN` modelled
  on CZ-101 factory #6 `ELEC. ORGAN` — two-line detuned organ — and original bass/keys/pad/lead/bell/FX voices;
  no SynthLib or Casio bytes), the bank catalogue including the ten `.syx`/`.names` files and provenance doc, and
  `SavedCeazyBank`.
- [x] **Step 3: Run gates** from `rust/`: nextest, clippy, fmt check green.
- [x] **Step 4: Update Progress** and commit — `feat(app): CEAZY starter and bundled bank catalogue`.

### Task 3b: `DeviceKind::Ceazy`, state, renderer and save file (acid-app)

**Files:** Modify `ceazy_banks.rs` (add `fill_if_silent_with`), `src/device.rs`, `src/state.rs`,
`src/audio/renderer.rs`, `src/persist.rs` (`SavedCeazy`, `SAVE_VERSION = 57`, apply/save/sanitise), `src/main.rs`,
and every exhaustive `DeviceKind` match (`ui/*`, `midi/performance.rs`, `demo_render.rs`, `record.rs`, …); Tests
`tests/ceazy_banks.rs` (fill/seed/moved-env), update `tests/persist.rs` and kind-count/device tests.

**Interfaces:** Produces `DeviceKind::Ceazy` (`ALL: [DeviceKind; 10]`, caption `CEAZY`, `has_kit`/`has_patch`/
`has_sample`: false, `has_roll`: true, `roll_face`: `RollFace::Chords`, `has_lfos`: false, `accepts_midi_fx`: true,
`patch_folder`: `None`); `ceazy_banks::fill_if_silent_with`; `SharedState::{ceazy_patch, want_ceazy_patch,
ceazy_voice, set_want_ceazy_patch, set_ceazy_patch, edit_ceazy}`; `Machine::Ceazy { ceazy, patch }` +
`service_ceazy` (follow `service_junior`: `set_patch` + `set_amp_env` only — `Junior` has no `set_params`);
`persist::{SavedCeazy { patch: Option<String>, bank: String }, default "ceazy", apply/save/sanitise,
SAVE_VERSION = 57}`; main resolution loop calls `ceazy_banks::fill_if_silent_with`.

- [x] **Step 1: Failing tests.** Persist tests pin `SAVE_VERSION = 57`, `SavedDevice` field `ceazy` (appended
  after `random`), save/load round-trip, fresh Ceazy device `amp_env` equals `CEAZY INIT`'s `amp_env()`,
  `fill_if_silent_with` preserves a moved `amp_env` on saved-voice resolution; picker/device tests expect ten
  kinds. Run tests — FAIL.
- [x] **Step 2: Implement** `DeviceKind::Ceazy` and all exhaustive arms, state seeding (`amp_env` seeded from
  `CEAZY INIT`) and accessors/edit helper, renderer `Machine::Ceazy`/`service_ceazy`, `ceazy_banks::fill_if_silent_with`
  with the moved-env preservation ruling, `SavedCeazy` + version bump + apply/save/sanitise, main fill loop. As the
  TX81Z round did in its Task 3, the face draw, selector id and main selector-focus arms are explicit minimal interim
  arms (no fake face controls) until Task 4 replaces them.
- [x] **Step 3: Run gates** from `rust/`: nextest, clippy, fmt check; fix all existing enum/count/persist test pins.
- [x] **Step 4: Update Progress** and commit — `feat(app): CEAZY device kind and save half`.

### Task 4: Curated CEAZY face, knob catalogue, tips and patch card (acid-app)

**Files:** Create `src/ceazy_knobs.rs`, `src/ui/ceazy_panel.rs`; Modify `src/device.rs`
(`Request::SetCeazyPatch`), `src/ui/{mod,face,dispatch,tips,device_card,switches,banks}.rs`, `src/main.rs`,
`src/state.rs` if a patch edit helper is needed, `src/midi/performance.rs` compile arms only; Tests
`tests/ceazy_live.rs` and existing face/learn/picker tests that enumerate faces.

**Interfaces:** Produces `CeazyKnob` catalogue (12 dials: Tone `VibRate`, `VibDepth`, `VibDelay`, `VibWave`, `DcaKey`,
`DcwKey`; Wave box `Wave1`, `Wave2`, `Octave`; Detune box `DetuneOct`, `DetuneNote`, `DetuneFine`; `ALL`/`index`/
`from_index`/`group`/`caption`/`read`/`publish`/`value_text`), `CeazyKey` catalogue (`Ring`, `Noise`, `DetuneDown`,
`DetuneUp` with read/publish/set rules), `ui/ceazy_panel::{LINE_SELECTOR_ID = "ceazy-line", line_cell, draw,
patch_card, CardAnswer::{Play(CeazyVoice), ImportSysex}}`; tips `Control::{CeazyLine, CeazyRing, CeazyNoise,
CeazyDetuneDown, CeazyDetuneUp, CeazyPatch, CeazyBank, CeazyImportSysex, ...}` + `Control::for_ceazy_knob` (one
mapping); egui ids `("ceazy-knob", slot)` and `"ceazy-line"`; `Request::SetCeazyPatch(CeazyVoice)`; main resolves
the voice and publishes `set_ceazy_patch`; `ui/mod.rs` maps `CardAnswer::Play` to `SetCeazyPatch` and explicitly
does nothing for `CardAnswer::ImportSysex` until Task 5 (the TX81Z Task 4 precedent — no `_` arm). No new
`PerformanceTarget` variants; shared `row_env` keeps its existing `AmpEnv` target; no template changes.

- [x] **Step 1: Failing tests.** `tests/ceazy_live.rs` drives `draw_panel` through `tests/common/mod.rs`: picker
  lists ten kinds with `CEAZY`; face draws the captions; each of the 12 dials publishes its patch field (including
  active-line key follow in `LineSelect::Two`); `LINE` steps/wraps 1→2→1+1'→1+2'; `RING`/`NOISE` set/clear the
  modulation bits and stay stored in single-line modes; `DOWN`/`UP` set detune direction; `WAVE 1/2` quantise over
  the 8 waveforms; `OCTAVE` steps −1/0/+1; `OCT`/`NOTE`/`FINE` detune fields; shared ADSR box seeds from a loaded
  voice and moving it overrides both lines' DCA while another voice reload restores the seed; heading opens the
  patch card showing `BANK: TakkaCeazy` and 11 banks; clicking a voice emits `SetCeazyPatch`; no new learn target
  labels/template rows mention CEAZY controls. Add unit tests for `CeazyKnob`/`CeazyKey` catalogue
  order/captions/mappings and tips distinct titles/ASCII. Run — FAIL.
- [x] **Step 2: Implement** catalogues, tips, face drawing over `layout::knob_rows`/`boxed`/`row_env`/`stepper`,
  heading, patch-card adapter and request handling; replace Task 3's interim face/selector arms; wire every face
  match/selector id; update existing picker/face-group/learn-highlight expectations for the tenth kind.
- [x] **Step 3: Run gates** — nextest, clippy, fmt check green.
- [x] **Step 4: Update Progress** and commit — `feat(ui): CEAZY curated face and patch browser`.

### Task 5: CEAZY SysEx import and user banks (acid-app)

**Files:** Modify `src/persist.rs` (`SavedCeazyBank`, `CeazyImportError`, `ceazy_banks_dir`,
`import_ceazy_sysex`, `list_ceazy_banks`), `src/device.rs` (`Request::ImportCeazySysex`), `src/main.rs` (file
dialog `Casio CZ SysEx` filter, import handler, notices, bank refresh), `src/ui/ceazy_panel.rs`/`ui/mod.rs` card
answer mapping if not completed in Task 4; Tests `tests/ceazy_banks.rs` (import round-trip/non-overwrite/name
sanitising/cross-format reject/listing order), `tests/ceazy_live.rs` (IMPORT SYSEX button emits request; imported
bank appears in card), `tests/persist.rs` where the import seam is mirrored.

**Interfaces:** Produces `SavedCeazyBank { name: String, voices: Vec<PackedCeazyVoice> }`; `CeazyImportError`
(`Read`/`Parsed(SysexError)`/`Name`/`Write` with Display); `ceazy_banks_dir(data_dir) -> PathBuf` = `<data>/ceazy`;
`import_ceazy_sysex(data_dir: &Path, source: &Path) -> Result<SavedCeazyBank, CeazyImportError>` (atomic write,
unique name beside taken names, never overwrite, accepts 263/264 single & concatenated banks, rejects
Roland/Yamaha); `list_ceazy_banks(data_dir) -> Vec<SavedCeazyBank>` sorted by name; `Request::ImportCeazySysex`;
main uses `ceazy_banks::banks(&list_ceazy_banks(&dir))` for card resolution/refresh and shows `imported N CEAZY
voices from <bank>` notice.

- [x] **Step 1: Failing tests** for import success (single patch 264/263, concatenated bank), taken-name landing
  (`name 2`), wrong-format rejection leaving no file, list order, user voices named `VOICE 01`…, card showing
  imported bank and resolving its voice; run — FAIL.
- [x] **Step 2: Implement** persist import/list/error/dir, directory scanning (JSON), Request variant and main
  dialog/drain/refresh/notice; wire the card adapter to list imported banks.
- [x] **Step 3: Run gates** — nextest, clippy, fmt check green.
- [x] **Step 4: Update Progress** and commit — `feat(app): import CZ SysEx banks for CEAZY`.

### Task 6: Guide page, reference, pins and screenshot (docs)

**Files:** Create `docs/guide/src/37-the-ceazy.md`, `docs/guide/src/img/ceazy-face.png`; Modify
`docs/guide/src/SUMMARY.md`, `20-reference.md`, `img/README.md`, `docs/guide/check.sh`, and any current guide page
that enumerates chord-generating faces or the ninth kind; update `plans/phase 63/01-ceazy.md` Progress.

**Interfaces:** Guide page documents CEAZY's curated controls (`LINE`, `VIB *`, `DCA KEY`/`DCW KEY` active-line
rule, `WAVE 1/2`, `OCTAVE`, `RING`/`NOISE` paired-mode behaviour, `DETUNE OCT/NOTE/FINE`, `DOWN`/`UP`, shared
`ADSR` DCA macro, patch-only envelopes), the 8 waveforms/2 lines/8-or-4 voices, `TakkaCeazy` incl. `RAVE ORGAN`
and CZ-101 preset #6 inspiration, the 10 SynthLib banks with CREDITS/provenance + documented exception, and
`IMPORT SYSEX` (263/264-byte, nibble encoding, no checksum, bank concatenation, no names → `VOICE nn`); notes MIDI
learn for Ceazy controls is not yet offered (deferred). Reference page updates kind count/description; chord-face
wording and `check.sh` pin move from five to six faces (`CEAZY` added); new positive/gone pins for CEAZY,
`TakkaCeazy`, `RAVE ORGAN`, bank names, import facts and no Casio factory/CC0 claim. Screenshot via the fresh-Xvfb
recipe (`TAKKA_ACID_DATA_DIR` fresh, 2000×1400 display, window 1960×1340, pointer parked, capture after notices
clear); add `img/README.md` row + picture-session line; kill every app/Xvfb started.

- [x] **Step 1: Write the page and update cross-references/reference/pins.** Build the app if needed for the
  screenshot; run `./docs/guide/check.sh` — FAIL until pins/page/picture exist, then implement until green.
- [x] **Step 2: Take the fresh screenshot** with the documented recipe, verify display/window geometry, add
  metadata row, re-run `./docs/guide/check.sh` — green. Confirm no `takka-acid` or owned `Xvfb` remains.
- [x] **Step 3: Commit** — `docs(guide): document CEAZY`.

### Task 7: Branch review, fixes and pull request

**Files:** any file findings require; this plan's `## Progress`.

- [x] **Step 1: Review.** Dispatch a fresh read-only strong-tier reviewer with the design's and this plan's
  Files/Interfaces blocks and the branch diff against the baseline (`main` once the stacked baseline PR #111
  lands; otherwise the phase-62 baseline commit `1408bf3`, noted in Progress). It reports; it does not edit.
- [x] **Step 2: Act on findings.** Fix every Critical/Important finding and every executable Minor; record
  dispositions (including any stood ruling and its cost) in Progress; re-run all gates and the guide check.
- [x] **Step 3: Commit, push and open the PR** (never push to `main`) after gates are green; record PR URL in
  Progress.

## Progress

- **Planning** — done (2026-12-28): design `docs/superpowers/specs/2026-12-28-ceazy-design.md` written; fresh
  builder-check findings ruled in the design (active-line key follow, line-1 DCA seed + both-line override, moved
  ADSR surviving save/load without a new `SavedCeazy` field, RING/NOISE inert-but-stored in single-line modes);
  plan written; branch `phase-63-ceazy` created from `phase-62-rename-junior-texzy` (`1408bf3`; baseline PR #111
  stacked — rebase/compare once it merges); the 232 SynthLib patches were downloaded into 10 categorised banks
  under `rust/crates/acid-app/ceazy_banks/` with `CREDITS.md`; no implementation code written yet — begin Task 1.

- **Task 1 — done (2026-12-28).** Added `acid-core::ceazy` (`patch.rs`, `sysex.rs`, `mod.rs`; registered in `lib.rs`),
  commit `b9145ab`. **What landed:** `PATCH_LEN` 128, `PackedCeazyVoice`, `CeazyPatch` with raw-byte-preserving
  accessors/setters, `LineSelect`/`Modulation`/`VibratoWave`/`Waveform` catalogues (`ALL`/`index`/`from_index`/`name`),
  `Step`/`StepEnvelope`, `amp_env()`, `default_patch()` (`CEAZY INIT`), `SysexError`, `ImportedCeazyVoices`,
  `parse_sysex` (263/264 single or concatenated), `encode_single_voice` (264 canonical, program `0x60`), `encode_bank`.
  **Rulings recorded while pinning the format against CZ.sysex.txt, CZ101_SYSEX_FORMAT.md, Kasploosh machine values,
  MAME upd933.cpp, and the real SynthLib `METAL_BASS_1` sheet/dump:**
  - Detune fine is the documented 6-bit nibble field stored left-shifted by two (`0x08` = fine 2, `0xFC` = fine 60); real
    SynthLib/VirtualCZ dumps carry all fine bytes as multiples of four and the sheet reads `METAL_BASS_1`'s `0x08` as 2.
  - Vibrato delay/rate/depth groups are three bytes `[value, low, high]` (the published tables print `[value, high, low]`);
    values 25..99 are the published tables in data order and 0..24 the published pattern; the printed delay row 87 first
    byte `67` is a typo for `57` and is corrected so encode/decode agree. Decode reads the value byte.
  - Envelope encodings follow Kasploosh: DCA rate 0..119 -> 99 (above 99 extends to 106), DCA level 0 or value+28; DCW
    rate byte+8; DCO level has the `0x40..0x43` gap. These reproduce the whole `METAL_BASS_1` sheet (including DCA
    levels 85/95). `Step::sustain` is level bit 7 for all kinds (DCW's sustain mark; carried verbatim on DCA/DCO so a
    decoded step re-encodes).
  - Key follow decodes from the xMV table byte: every real SynthLib sheet matches the table value even where some dumps
    leave the redundant xMD first byte undefined (`Analog bass 2` etc.); setters write both bytes. Unknown table bytes
    decode 0; raw bytes stay untouched.
  - Linear waveforms use code 0/1/2/4/5; Resonance I/II/III are waveform code 6 with the 3-bit window bits 1/2/3
    (window = waveform byte 1 bit 0 + byte 2 bits 7:6, per MAME's uPD933 register view). Modulation is byte 2 bits 5:3
    (4 = ring, 3 = noise); undocumented combinations (real dumps have 2 and 7) decode `Off` with bytes preserved. Line 2's
    modulation bits are stored but ignored and not exposed. `Step`/`StepEnvelope` live in `patch.rs` for Task 2 to use.
  - `amp_env()` seeds from line 1's DCA envelope (inverted rates for attack/decay/release, sustain/end level); the
    `CEAZY INIT` default has `(0, 0, 1, 0)` and open full-level DCA/DCW / flat DCO 8-step envelopes.
  - `parse_sysex` accepts strict concatenations of 263/264 messages (no gaps); canonical encode uses command `0x20` and
    program `0x60`, so the 232 prepared SynthLib voices all round-trip their 128 logical bytes byte-for-byte while the two
    messages with non-`0x60` program slots (`bass.syx`, `pads-strings.syx`) canonicalise only that slot byte.
  **Tests:** `tests/ceazy_voice.rs` (12) and `tests/ceazy_sysex.rs` (7) pin offsets, envelope/vibrato/detune/key-follow
  encodings, the `METAL_BASS_1` sheet and dump, 263/264/concatenated parsing, nibble order, malformed/foreign rejection,
  raw round-trips and `CEAZY INIT`. **Gates (from `rust/`):** `cargo nextest run --workspace` 2900 passed / 1 skipped;
  `cargo clippy --workspace --all-targets -- -D warnings` green; `cargo fmt --check` green. No app/Xvfb launched.

- **Task 2 — done (2026-12-28).** Added the CEAZY engine (`ceazy/{env,pd,vibrato,machine}.rs`; re-exported from
  `ceazy/mod.rs`, MAME BSD-3 attribution added to `rust/crates/acid-core/NOTICE`), commit `795a046`. **What landed:**
  `PdOscillator` with the uPD933 transfer functions for the five bent waveforms, the three windowed-synchronised
  resonance waves, first/second waveform pairing (12-bit phase counter, second wave on the high bit) and the
  pitch-dependent DCW clamp (`1 - min(1, freq / 5000)`); `EnvelopeRunner` reusing `Step`/`StepEnvelope` for
  DCA/DCW/DCO 8-step envelopes with sustain/end/direction, DCO 6.25-cent vs two-semitone units, `dca_rate_scale`
  and `dcw_effect_scale` key-follow; `VibratoLfo` (4 shapes, delay/rate/depth); `CeazyMachine`/`Ceazy` with 8
  single-line slots or 4 paired slots, detune on line 1'/2', ring/noise modulation in paired modes only, deterministic
  xorshift noise, mono `render_stereo`, and the same wrapper/`PolySurface`/`PolyPlayer` surface as `Junior`; the
  shared-ADSR macro plays both lines' full 8-step DCA while equal to `CeazyPatch::amp_env()` and overrides both lines
  with the shared ADSR once moved. No allocations in render (MAME transfer math and envelope rates are stack-only).
  **Rulings recorded:** the plan/design interface listed `set_params`, but like `Junior` (and per the no-303-tone-stage
  non-goal) the CEAZY machine exposes no `set_params` — it has no tone stage or rack LFOs to receive; Task 3's
  `service_ceazy` follows `service_junior` (`set_patch` + `set_amp_env` only). Noise modulation uses MAME's pitch
  modulation by noise (0 or +32 semitones, updated every 8 samples from a per-voice xorshift seed) and ring multiplies
  the second line by the first; both are ignored in `1`/`2` modes. DCW key follow scales the DCW amount (higher keys
  approach sine), DCA key follow scales the rate (higher keys shorten), and DCO level 66 is 12 semitones.
  **Tests:** `tests/ceazy_machine.rs` (13: 8/4 polyphony + stealing, distinct 8-wave spectra and DCW bend/clamp,
  waveform pairing, envelope sustain/release/key-follow/DCO units, detune in 1+1'/1+2', vibrato shapes/delay/pitch
  warp, ring/noise paired-only, ADSR seed vs moved override on both lines, release retirement, idle/panic silence and
  stereo/pan, wrapper and token release) and `tests/ceazy_no_alloc.rs` (oscillator, vibrato, machine and wrapper render
  allocate nothing). **Gates (from `rust/`):** `cargo nextest run --workspace` 2914 passed / 1 skipped;
  `cargo clippy --workspace --all-targets -- -D warnings` green; `cargo fmt --check` green. No app/Xvfb launched.


- **Task 3a — done (2026-12-28).** Added the CEAZY starter bank and bundled bank catalogue
  (`rust/crates/acid-app/src/ceazy_patches.rs`, `ceazy_banks.rs`; registered both in `src/lib.rs`; added only
  `persist::SavedCeazyBank` to `src/persist.rs`; staged the ten `ceazy_banks/*.{syx,names}` files and `CREDITS.md`;
  tests `tests/ceazy_patches.rs`, `tests/ceazy_banks.rs`), commit `feat(app): CEAZY starter and bundled bank catalogue`.
  **What landed:** 32 original `TakkaCeazy` voices authored as a typed `CeazyVoiceSpec` table compiled through the
  `CeazyPatch` setters, with `CEAZY INIT` equal to `default_patch()` and `RAVE ORGAN` a `1+1'` detuned Square
  two-line organ with vibrato (modelled on CZ-101 preset #6 `ELEC. ORGAN`); the bank catalogue with
  `CEAZY_BANK = "ceazy"` / `TAKKA_TITLE = "TakkaCeazy"`, the ten SynthLib banks in order
  (`bass` 70, `lead` 22, `organ` 3, `keys-pluck` 10, `bells-mallets` 10, `pads-strings` 11, `brass-horns` 2,
  `drums-percussion` 39, `sound-fx` 55, `user-misc` 10), `banks`, `resolve`, `has_voice`,
  `missing_notice_with`, `imported_voice_name` (`VOICE nn`), and `SavedCeazyBank` serde. No `SAVE_VERSION`,
  `DeviceKind`, state or renderer change (Task 3b scope untouched).
  **Rulings/notes recorded:** `banks(&[])` lists 11 built-in banks; only the `.names` sidecars name the SynthLib
  voices (`METAL BASS 1` is the 9th in `bass`), and the two downloaded non-`0x60` program slots in `bass.syx` /
  `pads-strings.syx` are canonicalised only at the message program byte by `encode_single_voice` while all 128
  logical voice bytes and every other message byte round-trip exactly (asserted per voice for all 232). The
  authored `TakkaCeazy` bank shares no 128-byte voice with any SynthLib bank (asserted), and `CREDITS.md`/module
  doc state SynthLib provenance, owner-directed documented exception and not-CC0 status. `RAVE ORGAN` uses
  `LineSelect::OnePlusOne`, `detune_fine = 10`, Square on both lines and vibrato depth 12.
  **Tests:** `tests/ceazy_patches.rs` (6: 32 unique ASCII names with `CEAZY INIT` first and `RAVE ORGAN` present,
  init equals `default_patch()`, `RAVE ORGAN` organ shape, packed round-trips, timbre span across all line
  selects/waveforms/modulations/vibrato shapes/octaves plus non-silent machine render for all 32, provenance
  prose) and `tests/ceazy_banks.rs` (10: 11-bank order/counts/names, all 232 voices parse and round-trip raw
  bytes and resolve by name, `METAL BASS 1` in `bass`, starter/SynthLib byte disjointness, starter and unknown
  resolution/fallback notice, imported `VOICE nn` naming/shadowing, `SavedCeazyBank` JSON round-trip, provenance
  prose and `CREDITS.md` facts). **Gates (from `rust/`):** `cargo nextest run --workspace` 2930 passed / 1 skipped;
  `cargo clippy --workspace --all-targets -- -D warnings` green; `cargo fmt --check` green. No app/Xvfb launched.

- **Task 3b — done (2026-12-28).** Added `DeviceKind::Ceazy`, its state/renderer/save wiring and bank fill in acid-app
  (commit `feat(app): CEAZY device kind and save half`), preceded by the supervisor-approved core fix commit `60a553c`
  (`fix(core): CEAZY INIT releases to silence`). **What landed:** `DeviceKind::Ceazy` is the tenth kind (caption `CEAZY`,
  `has_kit`/`has_patch`/`has_sample` false, `has_roll` true, `roll_face` `Chords`, `has_lfos` false, `accepts_midi_fx`
  true, `patch_folder` None) with explicit arms at every `DeviceKind`/`Machine` match across `device.rs`, `state.rs`,
  `audio/renderer.rs`, `persist.rs`, `main.rs`, `ui/*`, `midi/performance.rs`, `demo_render.rs`, `record.rs` and the
  sample/stretch helpers; `SharedState` gains the seeded `ceazy_patch`/`ceazy_voice` pair, `want_ceazy_patch`,
  `set_want_ceazy_patch`, `set_ceazy_patch` (seeds the shared `ADSR` box from the resolved patch), `edit_ceazy`, and a
  fresh Ceazy device seeds `amp_env` from `CEAZY INIT`; `ceazy_banks::fill_if_silent_with` resolves saved/wanted voices
  while snapshotting and preserving the device's applied `amp_env` (moved ADSR survives save/load); renderer gains
  `Machine::Ceazy` + `service_ceazy` (`set_patch` + `set_amp_env` only, following JUNIOR); `persist` gains
  `SavedCeazy { patch, bank }` appended after `random` with default bank `"ceazy"`, `SAVE_VERSION` 56 → 57, apply/save/
  sanitise/amp-env support; `main` runs `ceazy_banks::fill_if_silent_with(&state, &[])` in the device fill loop, emits
  the missing-voice notice, and its patch-card refresh returns empty until Task 5; interim face draw calls
  `row_perform::draw` only (no fake tone controls), `selector_id(Ceazy) = None` and main selector focus is `false` until
  Task 4.
  **Ruling recorded during the task (supervisor-approved):** the Task 3b renderer integration test exposed that Task 1/2's
  `CEAZY INIT` DCA envelope (full-open through end step 8) made a released note drone forever because
  `CeazyVoice::is_finished` requires `dca.value() < 1e-3`; fixed in the data rather than changing `is_finished` semantics:
  `CEAZY INIT` now holds full level at a sustain step 7 and step 8 falls to level 0 (`falling: true`, rate 70), in both
  `acid-core::ceazy::default_patch` and `ceazy_patches::BASE`; `amp_env()` now seeds `(0, 0, 1, 0.293)` (release nonzero),
  with a core regression test `fresh_init_patch_note_releases_to_silence_and_retires` and the init-seed expectation
  updated. A fresh Ceazy save writes its seeded voice name `CEAZY INIT` (like JUNIOR/TEXZY), while a field-less document
  loads `patch: None`, bank `"ceazy"`.
  **Tests:** `tests/ceazy_banks.rs` (+3: fresh seed, pick seeds, moved-env preserved through fill/fallback),
  `tests/persist.rs` (version pinned at 57 and `ceazy` JSON field, round-trip init voice/fresh seed, patch/bank/moved
  `amp_env` round-trip and preservation through fill, field appended after `random`, field-less default, `a_saved_device`
  updated), `tests/devices_live.rs` (ten kinds, picker counts/order, new `the_tenth_device_kind_is_the_ceazy`), and the
  kind-match/count/helper updates in `amp_env_live`, `device_box_live`, `face_groups_live`, `performance`, `rack_recall`,
  `random_box_live`, `renderer`, `repeat_random_live`, `song_edit`. **Gates (from `rust/`):**
  `cargo nextest run --workspace` 2939 passed / 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  green; `cargo fmt --check` green. No app/Xvfb launched.

- **Task 4 — done (2026-12-28).** Added the curated CEAZY face, dial/key catalogues, tips and shared patch-card adapter
  (`src/ceazy_knobs.rs`, `src/ui/ceazy_panel.rs`; registered in `src/lib.rs`/`src/ui/mod.rs`; `PanelState::ceazy_knobs`
  and `face.rs` reads; `ui/mod.rs` face/selector/card call; `device.rs` `Request::SetCeazyPatch`; `main.rs`
  selector-focus, card refresh and `SetCeazyPatch` handler; `ui/tips.rs` 20 new controls plus `for_ceazy_knob`/
  `for_ceazy_key`; tests `tests/ceazy_live.rs` plus non-drum/chord-face list updates in `device_box_live`,
  `face_groups_live`, `pattern_box_live`, `perform_live`, `tips_live`, `random_box_live`), commit
  `feat(ui): CEAZY curated face and patch browser`.
  **What landed:** `CeazyKnob` (12 dials: six Tone + three Wave + three Detune) with derived `ALL`/`index`/`from_index`,
  group/caption, one discrete `Field` mapping per dial, and one `CeazyKey` catalogue (`Ring`, `Noise`, `DetuneDown`,
  `DetuneUp`) with lit/read and click/publish rules; the face draws the six tone dials, `LINE` selector in cell 7
  (`LINE_SELECTOR_ID = "ceazy-line"`, stepper id, well painted with the shared well painter for the `1+1'`/`1+2'`
  glyphs), shared `row_env` ADSR box, `WAVE` box (three dials + stacked RING/NOISE keys) and `DETUNE` box (three dials +
  stacked DOWN/UP keys) over `knob_rows`/`boxed`, the patch heading in `device_box::layout(Ceazy).patch`, and the
  shared card adapter (`CEAZY PATCH`, `IMPORT SYSEX`, `CeazyBank`/`CeazyPatch`/`CeazyImportSysex` tips). egui ids are
  `("ceazy-knob", slot)`, `("ceazy-key", key.index())` and `"ceazy-line"`. `ui/mod.rs` maps `CardAnswer::Play` to
  `Request::SetCeazyPatch` and explicitly no-ops `CardAnswer::ImportSysex` until Task 5 (full match, no `_` arm); `main`
  resolves `SetCeazyPatch` against built-in banks (empty imported list until Task 5), publishes `set_ceazy_patch`, shows
  the missing-voice notice and marks dirty; main selector focus recognises `LINE_SELECTOR_ID`; card refresh uses
  `ceazy_banks::banks(&[])`.
  **Rulings/notes recorded:** `DCA KEY`/`DCW KEY` read/write line 2 only in `LineSelect::Two` and line 1 in `One` and
  both paired modes (one full match, no `==`); `WAVE 1/2` quantise to the eight `Waveform::ALL` entries via
  `round(position * 7)`, `OCTAVE` to `-1/0/+1`, detune `OCT`/`NOTE`/`FINE` to `0..3`, `0..11`, `0..60` (manual ranges;
  a loaded voice outside a dial's display range clamps on read and publishes the dial range on touch); `RING`/`NOISE`
  toggle their stored modulation bits with the other off and never touch `LINE` (audible only in paired modes), while
  `DOWN`/`UP` set one detune direction; dials/keys/selector have no learn targets and no new `PerformanceTarget` variants
  or template rows; the shared `ADSR` box keeps its existing `AmpEnv` target and live DCA-macro behaviour. The CEAZY
  card adapter resets any other synth's bank list to `ceazy_banks::banks(&[])` and the card list has 11 banks
  (`TakkaCeazy` + ten bundled). No app/Xvfb launched.
  **Tests:** `tests/ceazy_live.rs` (13: ten-kind picker and CEAZY row click; face captions/patch heading; all 12 dials
  publish/read back only their own field and dirty; active-line key follow in `Two` and `OnePlusTwo`; `LINE` steps/wraps
  and arrows/selector id; RING/NOISE stored/cleared in `One`/`Two` without switching line; DOWN/UP direction; WAVE 1/2
  quantise across all eight waveforms; OCTAVE -1/0/+1; OCT/NOTE/FINE ranges; shared ADSR seed/override-bytes-untouched/
  reload seed; heading opens card showing `BANK: TakkaCeazy`, 11 banks, bank menu, voice click emits `SetCeazyPatch`,
  IMPORT no-op until Task 5; no template row/label mentions CEAZY), `ceazy_knobs` unit tests (catalogue order/captions/
  mappings, key follow, wave/octave/vibrato/detune quantisation, RING/NOISE/DOWN/UP rules, value text) and `tips` unit
  tests (CEAZY controls distinct ASCII titles and one mapping per dial/key). **Gates (from `rust/`):**
  `cargo nextest run --workspace` 2966 passed / 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  green; `cargo fmt --check` green. No app/Xvfb launched.

- **Task 5 — done (2026-12-28).** Added CEAZY SysEx import and user banks (commit
  `feat(app): import CZ SysEx banks for CEAZY`). **What landed:** `persist::{CeazyImportError (Read/Parsed/Name/Write),
  ceazy_banks_dir (<data>/ceazy), import_ceazy_sysex, list_ceazy_banks}` mirroring the FM/JUNIOR/TEXZY seam — reads the
  `.syx`, parses through `acid_core::ceazy::parse_sysex` (263/264 single, concatenated banks; Roland/Yamaha/truncated/bad
  nibbles rejected), folds the stem with `patch_library::name_from_stem`, lands beside a taken name (`name 2`…), writes
  `<name>.json` atomically and never overwrites; `Request::ImportCeazySysex`; `ui/mod.rs` maps
  `CardAnswer::ImportSysex` to that request (explicit full match, no `_` arm); `main` opens the `Casio CZ SysEx` `.syx`
  dialog, imports, refreshes the card and shows `imported N CEAZY voices from <bank>` (or the error notice); `main`'s
  CEAZY patch-card refresh, `SetCeazyPatch` resolution/missing notice and per-frame bank fill now all use
  `persist::list_ceazy_banks(&data_dir)`. The panel adapter's fallback list stays `ceazy_banks::banks(&[])` until `main`
  refreshes it, matching the FM/JUNIOR/TEXZY adapters. No bundled bank data, guide or screenshot files changed.
  **Rulings/notes recorded:** `list_ceazy_banks` scans `<data>/ceazy/*.json` and sorts by bank name; imported voices resolve
  through the existing `VOICE nn` position naming; the per-frame bank load follows the other synths' `*_banks_needed`
  guard (card refresh or a pending CEAZY voice mismatch) so an idle CEAZY device does not rescan the folder every frame.
  **Tests:** `tests/ceazy_banks.rs` (+3: 264/263 single and concatenated import round-trip with name sanitising and
  taken-name landing `MY LEAD 2`, listing order with user-bank card keys and `VOICE 02` resolution, and foreign/manufacturer
  /truncated/broken rejection writing nothing); `tests/ceazy_live.rs` (IMPORT SYSEX now emits `ImportCeazySysex`; new test
  shows an imported bank in the card, plays `VOICE 01`, and resolves its packed bytes). **Gates (from `rust/`):**
  `cargo nextest run --workspace` 2970 passed / 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings`
  green; `cargo fmt --check` green. No app/Xvfb launched.

- **Task 6 — done (2026-12-28).** Added the CEAZY guide page, reference/kind/chord-face updates, `check.sh` pins and
  screenshots (commit `docs(guide): document CEAZY`). **What landed:** `docs/guide/src/37-the-ceazy.md` documenting the
  curated face (`LINE`, `VIB RATE/DEPTH/DELAY/WAVE`, active-line `DCA KEY`/`DCW KEY`, the shared `ADSR` DCA-macro seed
  and both-line override surviving save/load, the `WAVE` box with `WAVE 1`/`WAVE 2`/`OCTAVE` and stored-but-paired-only
  `RING`/`NOISE`, the `DETUNE` box with `OCT`/`NOTE`/`FINE` and `DOWN`/`UP`, patch-only 8-step DCA/DCW/DCO envelopes,
  second waveform/window and line-2 key follow), the eight waveforms, two-line 8/4-voice engine with quietest-voice
  stealing, no filter/chorus/velocity-to-tone/key split and mono output, `TakkaCeazy` (32 original voices, `CEAZY INIT`,
  `RAVE ORGAN` modelled on CZ-101 factory preset #6 `ELEC. ORGAN` and the rave-record inspiration), the ten bundled
  SynthLib banks with contributor/`CREDITS.md` provenance and the owner-directed documented exception (explicitly not CC0
  and not a Casio factory bank), and `IMPORT SYSEX` (263/264-byte forms, 256 nibbles low-then-high, no checksum,
  concatenated banks, rejection of other manufacturers/truncation/bad nibbles, no names → `VOICE 01`…, taken-name
  landing, `<data>/ceazy/<name>.json`, notices). It states plainly that MIDI learn for the Ceazy-specific controls is
  deferred and not yet offered, that its twelve dials, four keys, `LINE` selector and patch card are not learnable and
  unmapped in shipped templates, and that the shared `ADSR` box keeps the ordinary amp-envelope targets and the shared
  `RANDOM` box its usual device-scoped targets.
  **Other guide edits:** `SUMMARY.md` Part II line; `20-reference.md` tenth kind, `CEAZY` face paragraph, picker/roll/switch
  lists, chord-face wording and `ceazy/<name>.json` files row; `02-install.md` `ceazy/` store bullet; `05-the-three-cards`,
  `18-a-rack-of-devices` picker lists and tenth-kind link; chord-face count moved from five to six across `04-the-face`,
  `10-performance-row`, `18-a-rack-of-devices`, `20-reference`, `29-performance-templates`; `14-midi` CEAZY learn
  deferral; roll-face lists gained CEAZY in `20-reference`, `23-pattern-grids`, `27-the-poly-sampler`,
  `35-the-re-player`; `25-the-effects` pitched-track MIDI-effect list; `01-what-it-is` kind count.
  **Pins (`docs/guide/check.sh`):** page-37 positive facts for every caption/control/bank/import/provenance/learn-deferred
  phrase; book-wide `37-the-ceazy`, `ceazy/<name>.json`, tenth kind, six chord faces; page presence for CEAZY in 18/05/20/02
  and the reference CEAZY face; chord-face pin moved from five to six; gone guards against nine kinds, five chord faces,
  old CHOPPER-only picker/roll lists, CC0/community/factory-bank claims and learnable-CEAZY claims.
  **Screenshots:** fresh `Xvfb :634 -screen 0 2000x1400x24` (`getdisplaygeometry` `2000 1400` before launch;
  `getwindowgeometry` `1960x1340` at `WINIT_X11_SCALE_FACTOR=2` software GL), fresh empty
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-63-ceazy`, pointer parked at 1990,1390 before grabs, `import -window` uncropped.
  The debug app was launched and `+` at 1898,104 opened the ten-kind picker (`picker.png` retaken, rows at
  980,448…880 ending in `CEAZY`); clicking `CEAZY` at 980,880 and waiting ten seconds for the add notice gave the new
  `ceazy-face.png`. `img/README.md` gained the phase-63 picture-session line, the `ceazy-face.png` row and the
  `picker.png` retake note plus updated row description. The debug app PID 1355314 and `Xvfb :634` PID 1355210 were
  killed by exact PID; `pgrep` confirmed no `takka-acid` or `Xvfb` of this session remained (no pre-existing instance
  was present to disturb).
  **Gates:** `./docs/guide/check.sh` (from repo root) — `guide: ok`; from `rust/`: `cargo nextest run --workspace` 2970
  passed / 1 skipped, `cargo clippy --workspace --all-targets -- -D warnings` green, `cargo fmt --check` green.

- **Task 7 — review and fix pass done (2026-12-28); push/PR step left for the parent.** Fresh read-only reviewer
  judged the diff against baseline `1408bf3` at HEAD `32b9a47` (report in `.superpowers/sdd/task-7-review-report.md`,
  not persisted by the read-only child); verdict **BLOCK** with 4 Important and 5 Minor findings. All nine are settled
  in commit `f7bbb62` (`fix: address CEAZY branch review findings`) plus this plan update:
  1. **Important — truncated SysEx header panic (fixed).** `parse_sysex` now resolves the message length and checks
     `remaining < message_len` before reading the program byte, so `[F0,44,00,00,70,20]` returns
     `SysexError::WrongLength` instead of indexing past the message; regression cases for 5-, 6- and 7-byte truncated
     headers added to `malformed_messages_are_rejected` in `tests/ceazy_sysex.rs`.
  2. **Important — NOISE static one-shot pitch jump (fixed).** `CeazyVoice::tick` now re-evaluates the xorshift
     noise bit every 8 samples (`noise_counter & 7 == 0`), matching MAME's uPD933 cadence and the plan/guide wording.
     `ring_and_noise_modulate_only_in_paired_modes` now also renders a fixed +32-semitone detune and asserts the
     noise render differs from both `Off` (constant 0) and that fixed detune (constant +32), proving the modulation
     varies over time; paired-only behaviour is still asserted (`1`/`2` modes unchanged).
  3. **Important — face frames rewrote out-of-range `DETUNE OCT` (fixed).** `CeazyKnob::publish` now compares the
     clamped current value (`current.min(field.max) == target`) so an untouched display-out-of-range field (a real
     dump's octave 7) is never re-published; live test
     `an_out_of_range_detune_octave_survives_a_face_frame_until_the_dial_turns` loads an octave-7 voice, asserts its
     `to_packed()` bytes are unchanged after a frame, and asserts a dial turn still writes octave 1.
  4. **Important — CEAZY controls stayed live during LEARN (fixed).** `ui/ceazy_panel.rs` now reads
     `learn::active(state.learn)`: dials draw with a scratch position and skip publish/dirty, `LINE` ignores stepper
     deltas, and `RING`/`NOISE`/`DOWN`/`UP` ignore clicks while learning. Live test
     `the_ceazy_face_controls_are_inert_while_learning` drags every dial, clicks `LINE` up/down and every key in
     `Step::Choosing`, asserting the patch bytes are unchanged, `dirty` stays false and the learn step stays
     `Choosing` (mirrors the JUNIOR/CHOPPER non-learnable pattern).
  5. **Minor — duplicated active-line key-follow mapping (fixed).** `ceazy_knobs.rs` now has one
     `active_key_follow` reader and one `set_active_key_follow` writer — both matching `LineSelect` in one place —
     used by the `DCA KEY` and `DCW KEY` `Field` arms.
  6. **Minor — two `EnvelopeKind` enums (fixed).** `patch.rs` now imports `super::env::EnvelopeKind`; its private
     duplicate is deleted. No behaviour change.
  7. **Minor — stale comments/provenance (fixed).** `patch.rs`'s `CEAZY INIT` doc comment now says DCA holds at the
     sustain step and releases to silence at the end step (DCW still full open, DCO at base pitch); `CREDITS.md`
     no longer names a non-existent `libraries.json` — it says the multi-valued source tags were used to curate the
     grouping and are not shipped. **Ruling:** do not ship `libraries.json`; the raw tag dump lives only in the
     gitignored `.superpowers/ceazy-libraries/libraries/` scratch, and no bank `.syx`/`.names` bytes changed. Cost if
     wrong: re-sorting by the original tags later needs them re-fetched, not read from the repo.
  8. **Minor — plan bookkeeping (fixed).** Task 4 Steps 3 and 4 ticked above.
  9. **Minor — untested voice-stealing claim (fixed).** New `a_full_pool_steals_the_quietest_voice_then_the_oldest`
     in `tests/ceazy_machine.rs` settles eight notes, asserts the quietest velocity's note is the one replaced by the
     ninth, and asserts the oldest note is replaced when all levels tie (via `is_held`), matching the engine policy and
     `docs/guide/src/37-the-ceazy.md`.
  **Tests added/strengthened:** `tests/ceazy_sysex.rs` (3 truncated-header cases), `tests/ceazy_machine.rs` (noise
  variation against fixed +32 detune; new quietest-then-oldest stealing test), `tests/ceazy_live.rs` (+2: out-of-range
  detune octave preservation, LEARN inertness). **Gates after fixes:** from `rust/`, `cargo nextest run --workspace`
  2973 passed / 1 skipped, `cargo clippy --workspace --all-targets -- -D warnings` green, `cargo fmt --check` green;
  from the repo root `./docs/guide/check.sh` — `guide: ok`. No app or Xvfb launched; no bank data bytes touched.
  **Task 7 Step 3 (push and open the PR):** the phase-62 baseline PR #111 merged while this round ran; the branch was
rebased onto merged `origin/main` `0e5aa31b` (tree-identical to phase-62 tip `1408bf3`) so the PR contains only
phase-63 changes, verified all gates green again (`2973 passed / 1 skipped`, clippy, fmt, `guide: ok`), pushed
`phase-63-ceazy`, and opened **PR #112** — https://github.com/iansaiccount/takkaacid/pull/112.
The short commit hashes recorded earlier in this Progress are the pre-rebase phase-62-based commits; after the
rebase their branch equivalents are `8e94b8c9` (task 1 codec), `1dd51484` (task 1 progress), `1aafba32` (task 2
engine), `9f7394e3` (task 2 progress), `8d0b8750` (task 3a), `73c2a983` (CEAZY INIT fix), `807287d5` (task 3b),
`73e0f43d` (task 4), `8fbeed2a` (task 5), `26903128` (task 6), `57a6f1e8` (review fixes), `1c6a24b4` (this plan
update).

## Post-review bug fix — imported voices with a non-zero end level droned

- **Symptom:** loading `METAL BASS 1` and playing a note never reached silence until a sustain/ADSR knob moved.
- **Root cause:** the CZ end step is the release section, but `EnvelopeRunner::gate_off` marked a held end step
  finished immediately without ramping its level down, and `tick` played the stored end level as the final target;
  `CeazyVoice::is_finished` requires both `dca.is_finished()` and silence, so any DCA envelope with a non-zero end
  level (Metal Bass line 1 ends at level 95; 82 of the 464 bundled SynthLib DCA lines have this shape) kept the
  voice active and sounding forever. Moving an ADSR knob activated the shared ADSR override, whose release did
  reach silence, which is why that worked around it.
- **Fix (`env.rs`):** while released at/after the end step, `tick` ramps `current` to zero at the end step's rate
  (ignoring the stored end level and direction flag); `gate_off` leaves a held end step in place for that ramp
  instead of setting `finished`. Other envelope steps and the shared ADSR override are unchanged.
- **Regression tests:** `envelope_with_nonzero_end_level_releases_to_silence_at_the_end_rate`,
  `sustain_before_a_nonzero_end_step_still_releases_to_silence` and
  `metal_bass_like_patch_releases_to_silence_after_note_off` in `acid-core/tests/ceazy_machine.rs`; the real
  bundled-bank voice test `metal_bass_1_releases_to_silence_after_note_off` in `acid-app/tests/ceazy_banks.rs`.
- **Gates:** `cargo nextest run --workspace` 2977 passed / 1 skipped, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh` all green.

## Post-review face fix — VIB WAVE is a selector before LINE

- **Symptom:** turning the `VIB WAVE` dial seemed to do nothing; the player asked for it to be a wave picker at the
  end of the tone row, before `LINE`.
- **Finding:** the dial did write `vibrato_wave` and the engine rendered the four shapes distinctly, but a four-detent
  continuous knob showed no current wave value, and the shape is only audible with `VIB DEPTH` above zero. New
  rendered-audio test in `tests/ceazy_machine.rs` proves all four shapes differ pairwise (threshold > 0.002 RMS), so
  the fix is the control and its legibility, not a missing engine mapping.
- **Fix:** `CeazyKnob` drops `VibWave` (now eleven dials, five in the tone row). `ui/ceazy_panel.rs` draws `VIB WAVE`
  as a second arrow selector (`ceazy-vib-wave`, caption `VIB WAVE`) in the sixth tone cell immediately before `LINE`
  in the seventh, displaying `TRIANGLE`/`SAW UP`/`SAW DOWN`/`SQUARE` and stepping/wrapping through `VibratoWave::ALL`.
  `ui::selector_ids` returns both Ceazy selector ids and `main` checks all of a face's selector ids for keyboard-arrow
  focus; the shared `Control::CeazyVibWave` tooltip explains its use and the `VIB DEPTH` condition. Tests updated:
  `tests/ceazy_live.rs` checks the new selector steps/wraps/clicks/arrow keys and is inert during LEARN; catalogue,
  tips, selector-id, and guide/reference/`check.sh` pins updated; `ceazy-face.png` retaken (fresh `Xvfb :647`) and
  `img/README.md` row/session updated.
- **Gates:** `cargo nextest run --workspace` 2978 passed / 1 skipped, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`).

## Post-review face fix — DCA KEY and DCW KEY are pickers after VIB WAVE

- **Ask:** `DCA KEY` and `DCW KEY` are limited 0..9 amounts rather than continuous, so make them pickers and move them
  after the `VIB WAVE` picker.
- **Fix:** `CeazyKnob` drops `DcaKey`/`DcwKey` (now nine dials, three in the tone row: `VIB RATE`, `VIB DEPTH`,
  `VIB DELAY`). `ui/ceazy_panel.rs` draws `VIB WAVE`, `DCA KEY`, `DCW KEY` and `LINE` as four arrow selectors in the
  last four tone cells in that order; the key-follow pickers show `0`..`9`, step/wrap on clicks or keyboard up/down, and
  edit the active line (line 2 in mode 2, otherwise line 1) through the shared `ceazy_knobs::{dca_key_follow,
  dcw_key_follow, publish_dca_key_follow, publish_dcw_key_follow}` accessors with `KEY_FOLLOW_MAX = 9`.
  `ui::selector_ids` returns all four ids so focus routing covers every picker; tips describe the pickers; tests cover
  stepping/wrapping, active-line editing and LEARN inertness; guide/reference/`check.sh` pins updated; `ceazy-face.png`
  retaken (fresh `Xvfb :648`) and `img/README.md` row/session updated.
- **Gates:** `cargo nextest run --workspace` 2978 passed / 1 skipped, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`).

## Post-review face fix — WAVE and DETUNE discrete controls are pickers

- **Ask:** the player found the `WAVE` and `DETUNE` controls hard to turn like dials; the only dial that still moved
  easily was `FINE`. Make the discrete controls arrow pickers and keep `FINE` as the only dial in `DETUNE`.
- **Fix:** `CeazyKnob` now holds four dials (three tone: `VIB RATE`, `VIB DEPTH`, `VIB DELAY`; one box: `FINE`).
  A new `CeazyPicker` catalogue in `ceazy_knobs.rs` owns the nine pickers in face order: the tone row's four
  (`VIB WAVE`, `DCA KEY`, `DCW KEY`, `LINE`) plus five compact box pickers in `WAVE` (`WAVE 1`, `WAVE 2`, `OCTAVE`)
  and `DETUNE` (`OCT`, `NOTE`). Each picker exposes caption, group/slot, count, current stop, well text (short waveform
  abbreviations for box cells, full names in tooltips), tooltip value, and wrapping `step`, with the active-line rule
  for key follow and the out-of-range detune-octave preservation kept. `ui/ceazy_panel.rs` draws the four tone pickers
  with the shared `stepper` and the five box pickers as compact arrow keys plus well in their box cells, with captions
  on the box caption baseline; `FINE` remains the `boxed::dial` in `DETUNE`'s third cell. `ui::selector_ids` stays the
  four focusable tone picker ids; box pickers are click-only, and their stable egui ids are pinned in a panel unit test.
  `tips::Control::for_ceazy_picker` maps all nine pickers exhaustively and the box picker tips explain the arrows;
  `ceazy_live.rs` covers the new picker clicks/wraps, the four-dial wheel moves, active-line key follow, LEARN
  inertness, and out-of-range detune-octave preservation. Guide page 37, reference page 20, `docs/guide/check.sh` pins
  and `img/README.md` were updated; `ceazy-face.png` was retaken on fresh `Xvfb :650` (fresh empty
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-63-wave-detune`, geometry `2000 1400` / `1960x1340`, pointer parked at
  1990,1390, uncropped).
- **Gates:** `cargo nextest run --workspace` 2983 passed / 1 skipped, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`). No app or Xvfb left running by this session
  (only the pre-existing user release app remained).
