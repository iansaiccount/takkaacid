# CEAZY — a Casio CZ-101 style phase-distortion machine

## Intent

Add a tenth device kind, **CEAZY**, inspired by the Casio CZ-101/CZ-1000 phase-distortion synth. It
brings the CZ sound the rack lacks — two-line phase-distortion voices, eight waveforms, eight-step
rate/level envelopes and the rave organ heard in 2 Bad Mice, Pizzaman and others — with the same patch
browser and SysEx import seam as FM, JUNIOR and TEXZY.

The player's decisions for this round:

- **Accuracy:** Option A — functional phase-distortion compatibility (the JUNIOR/TEXZY bar), using the
  CZ-101 manual and MAME's BSD-3 `upd933.cpp` transfer functions/rate behaviour as reference, not a
  bit-accurate chip emulation.
- **Face:** the curated shared-shape face (see below), with the deep 8-step envelopes patch-only.
- **Banks:** a self-authored `TakkaCeazy` starter bank including a rave-organ voice modelled on the
  CZ-101's preset #6 `ELEC. ORGAN`, plus the 10 categorised SynthLib CZ banks downloaded for this
  project (already in `rust/crates/acid-app/ceazy_banks/`).
- **MIDI learn:** ask the player once the synth is built. This round adds **no** new
  `PerformanceTarget` variants and no shipped template rows for the Ceazy-specific controls.

The research record is `.superpowers/cz101-research.md`; the downloaded bank provenance is
`rust/crates/acid-app/ceazy_banks/CREDITS.md`.

## Goals and non-goals

- `DeviceKind::Ceazy` (caption `CEAZY`), a poly/chord-roll device (`has_roll: true`, `roll_face:
  RollFace::Chords`, `has_lfos: false`, `has_kit`/`has_patch`/`has_sample: false`,
  `accepts_midi_fx: true`), with ten `DeviceKind` rows and every exhaustive `match` arm written out.
- A new `acid-core::ceazy` module: packed 128-byte voice + SysEx codec, a functional phase-distortion
  engine (8-waveform oscillator with windows and two-waveform pairing, 8-step rate/level envelopes,
  two lines, 8/4-voice pairing, detune, vibrato, ring/noise modulation), and a polyphonic machine
  reusing `PolyPlayer`/`PolySurface` and the shared machine surface.
- A curated shared-shape face: `CeazyKnob` dial catalogue + `LINE` selector + two boxed boxes +
  shared `ADSR` box mapped to the DCA envelope, hover help, and the shared patch card adapter for
  `TakkaCeazy` + the 10 SynthLib banks + imported user banks.
- Self-authored `TakkaCeazy` starter bank (32 original voices including `CEAZY INIT` and `RAVE ORGAN`),
  the 10 categorised SynthLib banks, and `IMPORT SYSEX` user banks in `<data>/ceazy`.
- Save file: `SavedDevice.ceazy` appended at the end, `SAVE_VERSION` 56 → 57, no legacy aliases.
- Guide: a new `37-the-ceazy.md` page, `SUMMARY.md`, reference wording/counts, a fresh screenshot and
  `check.sh` pins; all existing pins that enumerate kinds or chord faces updated.
- **Non-goals:** no bit-accurate uPD933 emulation or 40 kHz fixed-point stream; no ROM/firmware data;
  no Casio factory bank dump; no patch export or live MIDI dump/request; no second patch card; no
  per-step envelope editor this round; no MIDI learn targets/templates for the new Ceazy controls; no
  filter/chorus/303 tone stage; no change to other machines' rendered bytes.

## Anti-goals

- Copying GPL code (`pdsynth`, `cosmo-pd`) or Casio ROM data; using MAME's BSD-3 `upd933.cpp` as a
  reference requires attribution in `rust/crates/acid-core/NOTICE`.
- Bundling the SynthLib banks without the recorded source/contributor/exception provenance in
  `ceazy_banks/CREDITS.md`, or re-labelling them as original or CC0.
- A Ceazy face that borrows the 303 `Knob` catalogue or its captions: the CZ has no filter/303 tone
  stage, and a lying caption is the maintainability trap the project already paid for.
- A new `_` arm on a catalogue enum, a hand-kept position map, or a second SysEx/bank browser.
- Replacing an imported voice's full 8-step DCA envelope merely because it was loaded; the shared
  `ADSR` box is a live macro seeded from the voice, not a lossy rewrite at load.

## Constraints and pinned facts

- **SysEx format** (`CZ.sysex.txt`, `CZ101.sysex.txt`, `CZ101_SYSEX_FORMAT.md`, real SynthLib files):
  manufacturer `0x44`, header `F0 44 00 00 70+ch`; a voice is **128 logical bytes** transmitted as
  **256 nibble bytes** low nibble then high; **264-byte dump-to-CZ** (`cmd 0x20`, program byte,
  data at offsets `7..=262`) or **263-byte dump-from-CZ** (`cmd 0x30`, data at offsets `6..=261`);
  **no checksum, no bank message** — banks concatenate single-voice messages. All 232 SynthLib
  downloads validate (231 × 264 bytes, 1 × 263 bytes; normalised to 264 by inserting program `0x60`
  and command `0x20`). Voice names are not in SysEx; imported user voices are named by position as
  JUNIOR's are (`VOICE 01` …).
- **Engine** (manual p.28–41, `.superpowers/cz101-research.md`, MAME `upd933.cpp` BSD-3): two lines
  per patch, 8 voices in 1-line mode / 4 in 2-line mode; 8 panel waveforms (Saw, Square, Pulse,
  Double Sine, Saw Pulse, Resonance I/II/III) with per-line first/second waveform and window;
  DCO/DCW/DCA envelopes each 8 steps of rate/level with sustain/end/key-follow; DCO units (semitone
  vs cent intervals); line detune (direction/octave/note/fine); vibrato (4 shapes, delay/rate/depth);
  ring/noise modulation in `1+1'`/`1+2'`; DCW drives phase bend (0 = pure sine, 99 = waveform); no
  filter, velocity, aftertouch, key split or chorus; mono output (the rack supplies stereo/effects).
- **Face shape** (`layout::knob_rows`, `boxed`, `row_env`, `stepper`, `junior_panel`/`texzy_panel`
  precedents): seven tone cells (six dials + one selector), a shared `ADSR` box, and two 56 px boxes
  of three dials + two stacked keys / right column.
- **App plumbing** (current baseline `phase-62-rename-junior-texzy`, `DeviceKind::ALL` nine entries,
  `SAVE_VERSION = 56`): every `DeviceKind` match is written out; JUNIOR/TEXZY are the patterns for
  state `ArcSwapOption` patch + `want_*`/`*_voice` mutex pair, renderer `Machine` arm and
  `service_*`, `persist` saved half/import seam, and the shared patch card adapter.

## The design, as decided

### Names and modules

- Core: `acid_core::ceazy::{patch, sysex, env, pd, vibrato, machine}` (`pub mod ceazy;`), types
  `CeazyPatch`, `PackedCeazyVoice`, `Ceazy`, `CeazyMachine`, `CeazyLine`, `Waveform`, `LineSelect`,
  `Modulation`, `VibratoWave`, `Step`, `StepEnvelope`, `SysexError`, `ImportedCeazyVoices`.
- App: `device::DeviceKind::Ceazy`; `ceazy_patches.rs` (self-authored starter bank);
  `ceazy_banks.rs` (`TakkaCeazy` + 10 bundled SynthLib banks + user banks); `ceazy_knobs.rs` (face
  dial catalogue); `ui/ceazy_panel.rs`; `persist::{SavedCeazy, SavedCeazyBank, import_ceazy_sysex,
  list_ceazy_banks, ceazy_banks_dir, CeazyImportError}`.

### Patch model and SysEx codec (Task 1)

- `PackedCeazyVoice([u8; 128])` is the canonical storage form: used by banks, imported user banks,
  `CeazyPatch`, and the persist save of a voice; it round-trips every byte, including undocumented
  waveform codes or edge encodings. `CeazyPatch` wraps the raw bytes and a `name: String`; typed
  accessors decode the documented fields and typed setters rewrite only the bytes they own, using
  the pinned encoding tables, so untouched fields stay byte-identical.
- `parse_sysex(&[u8]) -> Result<ImportedCeazyVoices, SysexError>` accepts one or concatenated messages
  of either 263 or 264 bytes, validates the Casio header/command/nibble range/terminator, and rejects
  other manufacturers (Roland `0x41`, Yamaha `0x43`) and malformed input without crossing formats.
  `encode_single_voice(&PackedCeazyVoice) -> [u8; 264]` and `encode_bank(&[PackedCeazyVoice]) ->
  Vec<u8>` emit canonical 264-byte messages.
- Byte offsets and the three envelope/vibrato/key-follow/detune encodings are pinned as test
  constants from the fetched specs, MAME's `upd933.cpp` register view, and the real
  `METAL_BASS_1.syx` parameter sheet (`Line Select 1+2'`, octave `+1`, detune direction `-`, oct 1,
  note 0, fine 2; line 1 DCO Double Sine, DCW key follow 8, DCA key follow 6; etc.).
- Enums each have `ALL`, `index()`, `from_index()`, `name()` (captions), and no `_` arms:
  `LineSelect` (`1`, `2`, `1+1'`, `1+2'`), `Modulation` (`Off`, `Ring`, `Noise`), `VibratoWave`
  (Triangle, SawUp, SawDown, Square), `Waveform` (8 documented panel waves; undocumented raw codes
  remain in packed bytes). `default_patch()` is `CEAZY INIT`; `amp_env()` projects the DCA envelope
  to `AmpEnvSettings` for the shared box seed.

### Engine (Task 2)

- Functional float engine at the device sample rate: `Pd`/oscillator with a cosine table and phase
  remap for Saw/Square/Pulse/Double Sine/Saw Pulse, resonant/windowed-sync modes for Resonance
  I/II/III, first/second waveform pairing and window multiplication, DCW bend amount and
  pitch-dependent clamp; deterministic noise/xorshift; no sampler/303 filter stage.
- `StepEnvelope`: 8 rate/level steps with sustain point, end step, direction and DCO units; reused
  six times per patch (DCO/DCW/DCA × 2 lines); grows from the manual's rate/level model, with MAME's
  rate-table behaviour as numeric reference. Envelope timing curves are functional, not wall-clock
  hardware-identical.
- Two-line voice pairing: 8 single-line voice slots in `1`/`2` mode, 4 paired slots in `1+1'`/`1+2'`
  mode; line 1' / 2' pitch includes detune; ring/noise modulation applies in paired modes; vibrato
  LFO has delay/rate/depth/shape. `CeazyMachine`/`Ceazy` reuse `PolyPlayer`/`PolySurface` and expose
  the same machine surface as `Junior` (`new`, `set_patch`, `set_amp_env`, `set_params`,
  `set_transpose`, `set_pattern*`, transport, `midi_note_on/off`, `panic`, `render`,
  `render_stereo`, `sounding`, `pan`).
- The shared `ADSR` box is a **live DCA macro**: loading a voice seeds `SharedState::amp_env` from
  `CeazyPatch::amp_env()`; while the box equals that seed the machine plays the voice's full 8-step
  DCA envelope, and when the player moves an ADSR dial the machine uses an ADSR-shaped DCA override
  until another voice is loaded. All 8-step envelopes are patch-only otherwise.
- `NOTICE` records the MAME `upd933.cpp` BSD-3 reference; no GPL code is read into the crate.

### Curated face (Task 4)

Layout is the shared pitched shape (`kind`'s face draws every cell):

- **Tone row** — six dials `VIB RATE`, `VIB DEPTH`, `VIB DELAY`, `VIB WAVE`, `DCA KEY`, `DCW KEY`;
  seventh cell is the `LINE` selector cycling `1` / `2` / `1+1'` / `1+2'` (`egui` id `"ceazy-line"`).
- **Shared `ADSR` box** — `row_env::draw` with the DCA macro behaviour above.
- **`WAVE` box** — dials `WAVE 1`, `WAVE 2` (first waveform per line; quantised to the 8-waveform
  catalogue), `OCTAVE` (−1/0/+1); stacked keys `RING` / `NOISE` (both off = Off; mutually exclusive).
- **`DETUNE` box** — dials `OCT`, `NOTE`, `FINE`; stacked keys `DOWN` / `UP` (direction).

All dials/keys live in `CeazyKnob` / `CeazyKey` catalogues with one field-mapping each, `ALL` derived,
`read`/`publish` through `SharedState::edit_ceazy`, and captions/tips in `ui/tips.rs` (ASCII only, no
brand captions; compatibility prose may mention Casio CZ-101). `ui/ceazy_panel.rs` draws the shared
boxes, heading and patch card adapter (`CEAZY PATCH`, `IMPORT SYSEX`, `PatchTips`), with no second
browser. `has_lfos: false`; `panel` routing adds `DeviceKind::Ceazy` to every match and selector id.
MIDI learn: no new `PerformanceTarget` variants or template rows for Ceazy controls this round; the
shared `ADSR` box keeps its existing device-scoped `AmpEnv` target. Ask the player after the synth is
built.

### Banks, persistence and import (Tasks 3 and 5)

- `ceazy_patches.rs`: 32 original voices written for takka-acid, `CEAZY INIT` first (new-device
  default), `RAVE ORGAN` modelled on the CZ-101 factory #6 `ELEC. ORGAN` (two-line, detuned, the
  rave-record organ target), plus original bass/keys/pad/lead/bell/FX voices. All values published
  as original data; no Casio ROM or SynthLib patch bytes.
- `ceazy_banks.rs`: `CEAZY_BANK = "ceazy"` / `TAKKA_TITLE = "TakkaCeazy"`, then 10 bundled banks
  backed by `ceazy_banks/{bass,lead,organ,keys-pluck,bells-mallets,pads-strings,brass-horns,
  drums-percussion,sound-fx,user-misc}.{syx,names}` in that order, then imported `user:<name>`
  banks. The bank module doc and `CREDITS.md` state the provenance and the owner-directed documented
  exception for the SynthLib data. `banks`, `resolve`, `has_voice`, `missing_notice_with`,
  `fill_if_silent_with` mirror JUNIOR/TEXZY; SysEx names come from `.names`, user-imported voices
  by position.
- `persist`: `SavedDevice.ceazy` (`SavedCeazy { patch: Option<String>, bank: String }`, defaults
  `None`/`"ceazy"`) appended after the current last field `random`; `SAVE_VERSION` 56 → 57 with its
  doc comment; save/load/sanitise paths include Ceazy; `amp_env` save/load applies to Ceazy as to
  JUNIOR. `import_ceazy_sysex` parses a `.syx` and stores `<data>/ceazy/<name>.json` atomically,
  landing beside a taken name, never overwriting; `list_ceazy_banks` orders by name. `main` opens
  the file dialog (`Casio CZ SysEx` filter), resolves `SetCeazyPatch`, refreshes banks after import
  and surfaces notices; `Request::SetCeazyPatch(CeazyVoice)` and `Request::ImportCeazySysex` join
  the request catalogue.

## Rulings from the builder check

- **Per-line key follow behind one dial.** `DCA KEY` and `DCW KEY` read and write the active line's
  fields: line 2 when `LineSelect::Two`, otherwise line 1 (paired modes edit line 1; line 2's
  key-follow stays patch-only). This keeps a single-line `2` voice's dials audible and never
  silently rewrites both lines' bytes.
- **Per-line DCA envelopes behind the shared ADSR box.** `amp_env()` seeds the shared box from line
  1's DCA envelope. While the box equals that seed, **both** lines play their own full 8-step DCA
  envelopes unchanged; moving an ADSR dial applies the ADSR-shaped override to both lines' DCA
  envelopes until another voice is loaded. Other envelope kinds remain untouched.
- **Moved ADSR survives save/load; fresh devices start equal to the seed.** A freshly added CEAZY
  device seeds `SharedState::amp_env` from `CEAZY INIT`'s `amp_env()`, so its box equals the seed and
  its 8-step DCA envelope plays immediately. `set_ceazy_patch` seeds the box when the player picks a
  voice, but `ceazy_banks::fill_if_silent_with` resolving a saved voice preserves the device's
  already-applied `amp_env` (the loaded `SavedDevice.amp_env`), so a moved box survives save/load
  without adding a `SavedCeazy` field or changing other machines' load path.
- **RING / NOISE in single-line modes.** The keys always read/write the patch's modulation bits
  (off/ring/noise) and never auto-switch `LINE`; the bits stay stored when `LINE` is `1` or `2` but
  are audible only in `1+1'` / `1+2'`, as the tooltip and guide say. Switching back to a paired mode
  restores their effect; no bytes are lost.

## Approaches considered (and why the chosen ones)

- **Engine:** functional phase distortion at the app sample rate (chosen) vs bit-accurate uPD933 chip
  stream (rejected for this round: much larger fixed-point/interleave/resample work, ROM/validation
  needs, beyond the JUNIOR/TEXZY bar); vs reusing the 303 tone stage (rejected: CZ has no filter and
  that would be a different instrument).
- **Face:** shared pitched layout with a CZ dial/box catalogue (chosen) vs dedicated CZ panel layout
  (more faithful sectioning but new geometry/screens per the research) vs 303 knobs (rejected, lying
  captions).
- **Banks:** self-authored starter + the 10 downloaded SynthLib banks under documented exception
  (chosen by the player) vs self-authored + import-only (cleaner licence but the player wants the
  downloaded libraries available) vs a Casio ROM dump bundle (no clean source/rights).
- **Difficulty envelopes on the face:** shared ADSR macro over DCA + everything else patch-only
  (chosen: fits the curated face; full 8-step editor is its own future round). MIDI learn targets
  deferred until the player hears/uses the built synth.

## What is left to the builder

Exact numeric phase-transfer tables, DCW clamp and envelope rate curves inside the functional
engine; exact `CeazyPatch` accessor shape and raw-byte encoding functions pinned by the tests; the
32 original `TakkaCeazy` voice values and names (including `RAVE ORGAN`); exact UI box caption/help
copy and the `check.sh` pin wording; the screenshot and its `img/README.md` row; and any finding the
review raises.

## Verification and review focus

- Gates from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`; `./docs/guide/check.sh` when the guide moves. No `takka-acid` or
  `Xvfb` left running.
- Core tests: byte offsets/envelope encodings and 264/263 parsing/round-trip against a real fixture;
  all 8 waveform spectra distinct; envelope rise/sustain/release/end/key-follow; 8 vs 4 voice pairing;
  ring/noise; vibrato; no allocations in the render path.
- App tests: self-authored bank count/names/RAVE ORGAN; all 11 built-in banks parse with names/counts
  and `METAL BASS 1` is in Bass; CREDITS provenance wording; import round-trip/non-overwrite and
  cross-format rejection; curated face live test (dials/selector/keys write patch fields, card opens
  and plays, heading); persist version 57 pins and round-trip; picker shows ten kinds; no new learn
  targets/templates for Ceazy controls.
- Review focus: every `DeviceKind` match has a real Ceazy arm; no 303-stage captions or lies; shared
  patch card reused; SysEx never crosses formats and all 232 SynthLib voices survive round-trip; raw
  bytes preserved; no GPL/ROM/Casio data; bank provenance/licence recorded; `SAVE_VERSION = 57`;
  no allocations on the audio path; imported voices' full DCA envelopes play unless their ADSR box
  is moved; guide/reference counts and pins updated; no brand names in new UI captions beyond
  compatibility/provenance prose.
