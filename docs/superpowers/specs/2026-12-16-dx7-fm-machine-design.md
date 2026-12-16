# DX7-style FM machine — phase 1

Date: 2026-12-16

## Intent and why

The rack has a 303, a drum machine, a mono sampler and a polyphonic sampler. None of them is a frequency-modulation
synthesizer, so the sounds that made the Yamaha DX7 famous — electric pianos, bells, brass, FM bass, metallic hits — are
out of reach. This round adds a fifth machine: a **DX7-voice-compatible FM device** for takka-acid, with the existing
piano roll, mixer, rack document, tone strip and two rack LFOs, and a small factory bank written for this instrument.

M-VAVE's FM-1 is the reference point for the engine: it is a six-operator, 32-algorithm, DX7-voice-compatible synth whose
open browser engine (`m-vave/fm1_open/web/synth`, Apache-2.0) is a fixed-point port of Google's MSFA (the Dexed core).
The FM-1's stock firmware is not open source, its factory bank is largely recycled Yamaha/community DX7 patches with
unclear redistribution provenance, and its demo recipes are GPL-3.0. This round therefore uses **no M-VAVE firmware code
or patch data**: the engine is a Rust port of the Apache-2.0 MSFA reference, and the factory bank is original data
written for takka-acid. Players can still import their own DX7 `.syx` banks.

## Goals

- Add a fifth device kind, captioned `FM`, that plays DX7-voice-compatible FM synthesis: six sine operators, 32
  algorithms, DX7 4-rate/4-level operator envelopes, one-operator feedback with the DX7 special cases, pitch envelope,
  one LFO (six waveforms, delay, key sync), keyboard level/rate scaling, velocity sensitivity, ratio/fixed operator
  modes, detune/transpose.
- Base the machine on the sampler's pitched voice path: reuse the sequencer, poly note player, piano roll, MIDI-effect
  chain, mixer/rack/save wiring, tone strip and two rack LFOs. Remove sample zones, samples, regions/loops and waveform
  selection from this path; the FM engine replaces the sample source.
- Keep the existing control strip: the six tone dials (`TUNING`, `CUT OFF`, `RESONANCE`, `ENV MOD`, `DECAY`, `ACCENT`)
  and the two-LFO row keep their meanings, and the seventh knob band cell (the sampler's `ZONE`) becomes **`ALGO`** — a
  32-position detent selector for the voice's FM algorithm.
- Ship a self-authored factory bank of 32 original DX7-format voices, first voice `FM INIT`, with no data copied from
  Yamaha cartridges, Dexed/BMS/community banks, the FM-1, or any GPL source.
- Let the player import standard DX7 single-voice and 32-voice bank `.syx` files themselves (which covers loading an FM-1
  or DX7 bank the player supplies, without redistributing it).
- Keep the audio path allocation-free and lock-free, keep the machine's voice count bounded, and keep the sampler and
  every other existing machine bit-for-bit unchanged.

## Non-goals

- No bit-accurate Yamaha DX7 hardware emulation (YM21280/OPS cycle timing, DAC, exact detune curve). The target is
  MSFA-level DX7-voice compatibility.
- No full FM patch editor this round: no per-operator envelope/level/ratio/feedback editing, no operator graph screen, no
  envelope curve display, no random patch generator, no patch saving from the panel.
- No bundled FM-1/stock/Yamaha/Dexed factory bank, no FM-1 demo recipes, no FM-1 extension parameters, no 8-part
  multitimbrality, no FM-1 ARP/sequencer/effects chain (the rack already provides its own arp/chord/delay MIDI effects and
  audio effects).
- No DX7 SysEx bank export, librarian, or MIDI dump/import over the MIDI port this round (file import only).
- No new pattern grid or roll gestures, no new MIDI CC mapping beyond what the existing controls already offer, no MPE.
- No sample zones or waveform controls on the FM machine.

## Anti-goals (what would make this wrong)

- Shipping any patch data or source code that is not clearly cleared for this MIT workspace (Yamaha/community ROM
  patches, `fm1_open/app/*` GPL sources, Felucca GPL firmware, Dexed outside its Apache-2.0 MSFA directory).
- Changing the sampler, poly sampler, 303 or drum machine output, timing, note ownership or saved documents beyond the
  save-version bump.
- A note that clicks, hangs, or leaks a sounding voice when stolen, released, paused or stopped; a block-size-dependent
  tick or envelope.
- A second geometry/catalogue/test harness for the FM face or a `match` fallback that silently gives the new kind the
  wrong behaviour.
- Any allocation, lock, unbounded queue or `sin()`-per-sample call on the audio path.
- A new device that reads old saved documents wrongly, or old builds misreading new documents.

## Constraints and current shape

- `DeviceKind` in `rust/crates/acid-app/src/device.rs` is the one catalogue of machines (`Acid`, `Drums`, `Sampler`,
  `PolySampler`) with exhaustive, no-`_` predicates (`has_kit`, `has_patch`, `has_roll`, `accepts_midi_fx`, `enabled`).
  Adding `Fm` fails to compile wherever a kind decision is owed; those failures are the checklist of integration sites.
- The sampler's shared core (`acid-core::sampler::SamplerMachine`, `Sampler`/`PolySampler`, `PolyPlayer`, `FxBridge` in
  `rust/crates/acid-core/src/sampler.rs`) owns voice allocation/ownership, pattern-to-note playback, MIDI-effect token
  mapping, the two rack LFOs and the shared tone/filter/VCA stage (`acid-core::voice::Voice`). The app renderer
  (`rust/crates/acid-app/src/audio/renderer.rs`) abstracts both sampler variants with `SamplerSurface` and
  `service_sampler`; `SamplerSurface` is currently sampler-shaped.
- `ui/roll.rs` is the piano roll, shared by pattern editing; `DeviceKind::has_roll()` gates the `ROLL` switch, roll face,
  mini preview, step entry and key handling. Roll code currently knows `PolySampler` in a few places.
- `ui/sampler_panel.rs` draws the sampler face: patch heading/card, six dials, `ZONE` in the seventh cell, the LFO row
  and the performance row, all from `Knob::ALL` and `LfoControl` catalogues. `ui/tips.rs` is the tooltip catalogue;
  `ui/switches.rs` is the switch catalogue. Tests drive `draw_panel` through real egui frames (`tests/*_live.rs`,
  `tests/common/mod.rs`).
- `SharedState` carries per-device atomics and `ArcSwap` snapshots; `Parameters` is read once per block by
  `AudioRenderer`. Patches are published to the audio thread through `ArcSwap`-like handles; the renderer services
  patch changes and held-note edges once per block.
- `persist::SavedState` (`SAVE_VERSION = 27`) stores each device as `SavedDevice { kind: String, knobs, sampler:
  SavedSampler, ... }`; append-only `#[serde(default)]` fields are the convention, and `tests/persist.rs` pins the bytes
  and migration messages. Dialogs live in `main`; path/file helpers live in `persist`.
- The guide is `docs/guide` (mdBook), with `docs/guide/check.sh` pinning facts and negative guards, and screenshots
  documented in `img/README.md`.
- Licence: workspace is MIT; only Apache-2.0-compatible reference code and original data may enter the tree. Apache
  notices for any ported MSFA-derived code must travel with the source.

## Approaches considered

1. **Port the Apache-2.0 MSFA-derived engine to Rust and reuse the sampler voice path (chosen).** Port the fixed-point
   `dx7core`/`dx7env`/`dx7lfo`/`dx7note`/`dx7pitchenv` logic from `m-vave/fm1_open/web/synth` (itself MSFA-derived) into
   `acid-core` behind a clean Rust `FmMachine`, then house it in the existing pitched poly machine seam: same
   `PolyPlayer`/piano-roll/MIDI-fx/tone-strip/mixer plumbing with a new FM source replacing the sample source. Highest
   sonic fidelity per unit of work, bounded (~2k lines of reference), permissive licence, and testable against reference
   renders. The cost is a careful fixed-point port and a small generalisation of the sampler-only voice machinery.
2. **Use the `dx7` Rust crate (`spacejam/dx7`, MIT, Plaits-derived).** Fast to start, but it is an approximate f32 voice
   engine without full DX7 voice parameters or MSFA fidelity, and still needs the same machine/UI/roll/persistence
   integration. Rejected: the sound and patch-compatibility bar is lower while integration cost is unchanged.
3. **Clean-room f32 DX7 implementation from the SysEx spec.** No C to port, but FM is nonlinear: envelope tables,
   feedback ordering and level scaling are where the character lives, and reproducing them from prose is a much larger
   risk than porting a documented Apache-2.0 reference. Rejected for phase 1.

## Design

### Engine — `acid-core` FM module

- Add a self-contained FM engine module in `acid-core` (e.g. `fm/` with core, envelope, LFO, pitch envelope, note/voice,
  tables, sysex), ported from the Apache-2.0 MSFA/FM1 reference with attribution headers and a repository notice. The
  authoritative source is `m-vave/fm1_open` commit `1c93fc6b3cf8a121b0cd1f96c117583972779087` (`web/synth/dx7*.c` and
  headers, Apache-2.0 per its `THIRD_PARTY.md`); attribution covers Google's MSFA and M-VAVE's modifications. Keep
  the reference's fixed-point arithmetic (wrapping where C arithmetic wraps) and lookup tables; no `sin()`/`exp()`
  per sample. The pinned C reference is a development oracle only: golden vectors are generated from it with checked-in
  dev instructions/commands and committed as fixtures, so `cargo test` needs neither network nor a C compiler.
- The voice model is the standard DX7 packed voice: six operators (each with rate/level envelope, keyboard scaling,
  rate scaling, amp mod sensitivity, velocity sensitivity, output level, ratio/fixed mode, detune, key sync) plus
  global algorithm, feedback, oscillator key sync, LFO, pitch envelope and transpose/name. A `FmPatch` is the parsed
  voice; the 128-byte packed form is the wire format for `.syx` and bank storage.
- 32 algorithm tables and feedback ordering match the reference exactly, including the special handling for algorithms
  4, 6 and 32. Voice output is summed mono; the existing mixer pan/strip routing applies after the machine.
- Add a **64-sample internal control quantum** (as in the reference) fed by an accumulator, so the app's callback block
  size (and block splits from MIDI-effect events or sequencer steps) cannot change envelope/LFO timing. All rate
  increments are derived from the host sample rate, not assumed 44.1 kHz: timing at 44.1 and 48 kHz is pinned by tests.
- Voice count: **8 polyphonic voices** in phase 1 (a fixed array; benchmark 16 in the same round and raise only if the
  measured margin is comfortable). Voice allocation mirrors the sampler's ownership model (keyboard vs sequence owners,
  release precedence, oldest/quietest steal, fixed note IDs); a stolen voice fades/silences cleanly and never releases
  another owner's note. A one-pole DC blocker and conservative output scaling/soft limiting keep the FM sum in range.
- **`FmMachine` interface:** exposes the pitched-machine operations the shared players and renderer need — `set_patch`,
  `set_params` (algorithm override, transpose, tone knobs, LFOs), `note_on/off` and `midi_note_on/off`, `strike`/
  `release_note` token operations, `sounding`, `is_held`, `held`/`held_into`, `pan`, `render`, plus the shared
  sequencer/pause/stop hooks. To avoid a second copy of the player/bridge logic, extract the source-agnostic
  `SamplerMachine` surface into a trait (or generic pool) used by both `SamplerMachine` and `FmMachine`, and make
  `PolyPlayer`/`PolyPatternFx`/`FxBridge` and the renderer's `SamplerSurface` work over it. The sampler's existing
  behaviour and output must remain bit-identical.
- **Tone/filter/VCA semantics on FM.** DX7 operator envelopes are the only note-amplitude envelope: no sampler VCA
  envelope (2 ms attack, 0.35 sustain, 20 ms release) sits on top, no release tail is cut short, and a voice stays active
  until its DX7 envelopes reach silence after release. Velocity is applied only by the DX7 voice's own velocity
  sensitivity (no second `velocity_to_gain`). The shared tone stage applies per FM voice after the six-operator sum, as
  it does for a sampler voice: `TUNING` transposes the FM note; the shared ladder filter runs with `CUT OFF`,
  `RESONANCE`, `ENV MOD` and `DECAY` driving its filter envelope; `ACCENT` keeps its filter kick and accent output lift
  on that post-FM stage. The two rack LFOs remain the existing performance modulators on top (pitch, cutoff, amp/LFO
  tremolo, pan, etc.). Voice stealing uses a short fade independent of the DX7 envelopes.
- Independent of the machine's rack LFOs, each FM voice runs the DX7 LFO from its patch (waveform, speed, delay, pitch
  and amp modulation, key sync); the rack's two LFOs remain the existing performance-row modulators on top.

### Device, face and controls

- Add `DeviceKind::Fm`, caption `FM`, appended to `DeviceKind::ALL` (the picker derives rows from `ALL`; five rows must
  fit the picker layout). Kind predicates: no kit; no sample patch (`has_patch` stays the sample-patch question — split
  out an explicit LFO-row/pitched-face predicate if needed so `FM` shows the LFO row without entering sampler patch
  reload); `has_roll() = true`; `accepts_midi_fx() = true`; `enabled` shares `MAX_DEVICES`.
- Face: the pitched sampler face layout with the FM identity — patch heading, six tone dials, the seventh cell as the
  **`ALGO`** detent knob, the LFO row and the performance row. Share the existing sample-panel/layout primitives rather
  than copying geometry; extract shared pieces only as needed so sampler and FM cannot drift. `ALGO` is a discrete
  32-step dial with a caption and tooltip; its value is the voice's algorithm override.
- **Patch heading/card:** clicking the heading opens an FM patch card listing the 32 factory voices (first `FM INIT`)
  and any imported voices/banks, grouped and scrollable in the existing card idiom. Choosing one loads that voice onto
  the device and resets `ALGO` to the voice's stored algorithm. The card also has `IMPORT SYSEX`, which opens a file
  dialog through `Request`/`main`; parsing and storage are plain path functions so they are testable headless. A missing
  or invalid patch selection falls back to `FM INIT` with a `PanelState::notice`; import errors also land in `notice`.
- `ALGO` reads/writes an FM-specific atomic on the device state (0..31). It is part of the FM machine's state, not the
  shared 303 `Knob::ALL`; it is persisted with the device and applied to the playing voice live (the same snapshot rule
  as other edits: existing sounding voices keep their timbre until the next note unless the engine already updates
  voice params safely; tests pin the chosen rule).
- The sampler `ZONE` knob, zone list, trim handles, sample/region controls and `WAVEFORM` switch do not appear on the FM
  machine. Tips, switch applicability and picker rows are derived from the catalogues (`Knob`, `Switch`, `Control`,
  `DeviceKind`) with no `_` arms and no second positional lists.

### Factory bank and `.syx` import

- **Factory bank:** 32 original DX7-format voices authored for takka-acid in source as data (name, six operators,
  algorithm, feedback, LFO, pitch envelope, etc.), packed/unpacked through the engine's own voice codec. First voice is
  `FM INIT` (a clean, useful starting sound). Names are unique ASCII (10-char DX7 limit), and the set covers common FM
  families (e-piano, bell/chime, FM bass, brass, organ, string/pad, pluck/clav, marimba, metal hit, lead). The bank is
  documented as original work, not derived from Yamaha, Dexed, community or FM-1 data.
- **`.syx` import:** accept standard DX7 single-voice (163-byte) and 32-voice bank (4104-byte) messages with checksum
  validation; ignore extension parameters; reject malformed/truncated files with a message. Imported voices are stored
  in the app data directory in an FM patch folder in the same JSON/voice format, so they load without re-importing.
  Import is file-based only (no MIDI dump) and there is no export this round. A duplicate name gets a suffix or a
  distinct stored id so selection stays unambiguous.
- Factory and imported voices both publish to the audio thread as an `Arc`-wrapped `FmPatch` (like the sampler's
  `Patch`) through the existing single-writer/atomic publication pattern; the audio thread only swaps/clones an `Arc`
  and never reads a file or allocates.

### Persistence

- Add an append-only `fm: SavedFm` block (`#[serde(default)]`) to `SavedDevice`: selected voice name (or stable id),
  `algo` override, and nothing else required for phase 1. Bump `SAVE_VERSION` from 27 to 28 with a version note; a v27
  document opens with no FM devices and unchanged existing devices.
- Existing `SavedDevice` fields/order stay; old documents load unchanged. `DeviceKind::Fm` round-trips by its caption
  string (`"FM"`). `tests/persist.rs` pins the new version, the migration message, the FM device round-trip and the
  malformed/unknown-FM-selection fallback.
- Panel state that survives a save travels through `SavedState`, not a side channel.

### Docs and screenshots

- Update the guide: rack picker (`18-a-rack-of-devices`), device card (`19-a-devices-card`), reference page
  (`20-reference`) with the `FM` face, `ALGO`, patch card, import and controls; a dedicated FM page (new page in
  `SUMMARY.md`, cross-linked from the rack and sampler pages) explaining the FM machine, patch choices and `.syx`
  import; touch `23-pattern-grids`, `24-the-mixer`, `25-the-effects`, `26`/`27` where they list machine kinds; update
  `EAR_TESTING.md` listening checks and `README.md`; update `docs/guide/check.sh` pins (new device name, `ALGO`,
  import/error wording, negative guards for old counts) and retake/add the FM face + picker screenshots per
  `img/README.md` (verified display, fresh data dir, parked pointer, correct window size).

### Tests that make it safe

- **Engine units:** algorithm routing tables and feedback special cases; operator frequency ratio/fixed mode; 4-rate/
  4-level envelope stages and timing; pitch envelope; LFO waveforms/delay/sync; keyboard level/rate scaling; velocity
  and amp-mod sensitivity; DC blocker/headroom; voice allocation, stealing and note-owner release; silence when idle;
  no allocation during render/events.
- **Reference comparison:** a test-visible raw render seam on the FM voice/core returns the summed six-operator value
  before the DC blocker, limiter, shared filter/accent/VCA, rack LFOs, pan and mixer. At 44.1 kHz, representative
  voices/algorithms (including feedback algorithms 4/6/32, fixed/ratio modes, pitch envelope, LFO and scaling) match
  golden fixed-point fixtures bit-exactly, and renders split into different block sizes produce identical samples. The
  FM1 reference assumes 44.1 kHz while this port scales rates to the host rate, so 48 kHz has no bit-exact golden; tests
  pin envelope/LFO/pitch-envelope timing in seconds to within one 64-sample control block of the 44.1 kHz reference, the
  same pitch/timbre character within a documented tolerance, and finite in-range levels. End-to-end `FmMachine::render`
  tests cover the DC blocker, headroom/limiting, the filter/tone/LFO stage, clicks on stealing and silence when idle.
  SysEx pack/unpack round-trips and checksum/malformed rejection are engine unit tests.
- **Machine integration:** `FmMachine` through pattern notes and live keys, piano-roll notes, MIDI effects chain on an
  FM track (delay/chord/arp), note ownership and voice stealing under overlapping keys/patterns, pause/resume/stop
  flush, transpose/reverse, mixer/sends/pan/mute, and `no_alloc` with the FM machine active (pattern + live + MIDI-fx).
- **Regression pins:** sampler, poly sampler, 303 and drums outputs unchanged (existing bit-exact tests); existing
  devices and v27 saves unchanged; picker/guide checks; factory-bank integrity (32 unique ASCII names, first `FM INIT`,
  valid voice codec round-trip).
- **UI/live tests:** FM face layout (six dials + `ALGO` in the seventh cell, no `ZONE`/sample controls), `ALGO`
  detent snapping and state writes, patch card listing/selection, import path through the main seam (with a headless
  path test for `.syx` storage), error notices, roll and step entry on the FM device, LFO row and tone knobs, save/load
  round-trip through `draw_panel` and `SavedState`. All tests use `tests/common/mod.rs` helpers.

## What is left to the builder

- Exact module/file split for the Rust FM engine, fixed-point word sizes and table generation (generated constants
  checked in), and the port's precise sample-rate scaling for envelope/LFO/phase rates.
- Exact trait/generalisation seam between `SamplerMachine` and `FmMachine` (trait bounds, `PolyPlayer`/`FxBridge`
  signatures, renderer `SamplerSurface`) that preserves sampler bit-exactness with minimal churn.
- The 32 factory voices' musical design and parameter tables, and the JSON/voice storage layout for imported banks.
- Exact patch-card layout/captions, how imported banks are grouped, and whether `ALGO` edits are live on sounding
  voices or held until the next note (with the chosen rule tested).
- The names of any new `Request` variants, `SharedState` atomics and persist path functions, following the existing
  patterns.
