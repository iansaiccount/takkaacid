# The CHOPPER — a breakbeat slicer — design

## Intent and why

The rack has three sample-shaped machines and none of them chops a break. The `SAMPLER`/`POLYSAMPLER` play pitched
zones with measured roots; the `RE-PLAYER` plays one long recording through one voice; the `DRUMS` play sixteen fixed
one-shots off a step grid. What is missing is the breakbeat instrument: one imported break, cut into sections, each
section triggered by a note at double or half speed, with a randomise that slowly evolves the pattern into the
timeline.

The player wants a **`CHOPPER`** device. Import a break and set its bar start and end; the break is sliced into one
section per grid step, and each section is a consecutive MIDI note — a note triggers its section, it never changes
pitch. A `SPEED` control plays everything at half, normal or double speed (tape-style repitch, not time-stretching).
The notes available to play, and to the randomiser, are exactly the section notes. A `REPEAT RANDOM` mode re-rolls the
slice triggers every bar with an amount knob, so a low amount gently evolves the pattern while song record captures the
evolution to the timeline.

The startpoint is the sampler family: the chopper keeps the sampler's tone stage, amp envelope (`ADSR`) and two LFO
boxes, and its piano roll, but swaps the zone patch for a slice table and the pitch tracking for a speed multiplier.

Time-stretching (pitch-preserving) and REX file import are **deferred to the following phase**; their requirements are
recorded at the end of this document so the next phase can be planned against them.

## Goals

- Add a ninth `DeviceKind`, captioned **`CHOPPER`**, with a slice table, no zone map, no measured root and no pitch
  tracking.
- Import a break of any length through the existing sample browser; a bar start/end editor (the sampler's trim-card
  idiom) sets the two markers that define the bar. No ten-second cut; the audio path still allocates nothing.
- Slice the break into `grid.steps_per_bar()` equal sections between the bar markers; section `i` maps to MIDI note
  `base + i` (`base` = MIDI 36, C2). A note plays only its section — never a pitch change. Notes outside the slice
  range are not offered by the face and are inaudible.
- A `SPEED` control with three detents — `HALF`, `NORM`, `DOUBLE` — scales playback rate by repitch: half speed drops an
  octave, double speed rises one. At `NORM` each slice's native length is exactly one grid cell, so triggering slice `i`
  on cell `i` reconstructs the break in time.
- Polyphonic: the chopper reuses the sampler's ten-voice pool, so a held slice's tail overlaps the next slice's attack.
- `REPEAT RANDOM`: a live mode (default off) that, at each bar wrap, re-rolls which slice fires on which step with an
  `AMOUNT` control (`0.0` = no change, `1.0` = full re-roll). Low amount drifts the pattern gradually; the bar's slice
  assignment stays within the slice notes. The result is recordable by the existing song record / clip automation, and
  the pattern the player started with is not overwritten (non-destructive).
- Inbuilt factory break banks for the main genres, selectable like the synth banks: nine genre banks (Funk, Hip-Hop,
  Jungle/DnB, Breakbeat, House, Techno, Dub, IDM, Rock), eight breaks each, bundled into the binary, licence-clean
  (CC0/royalty-free), and peak-normalised to the sampler's `CEILING` (0.89).
- Save data is versioned (`SAVE_VERSION` 47), old files open, and the guide, tooltips and screenshots describe the new
  device, the slice rule, `SPEED` and `REPEAT RANDOM`.

## Non-goals

- No time-stretching (pitch-preserving tempo change) this phase. Requirements recorded below.
- No REX (`.rex`/`.rx2`) import or export this phase. Requirements recorded below.
- No change to `SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`, `DRUMS`, their patches/kits/samples, their import paths or their
  tests.
- No MIDI effects on the chopper track: a chopper's notes are slice triggers, not pitches, so `accepts_midi_fx` is
  `false` (the drums' answer). No arpeggiator/chord on this kind.
- No per-slice pitch tuning, no reverse, no sustain loop, no end-point trim beyond the bar markers.
- No factory chop *patterns* bundled — the break banks are breaks only; the player programs chops or lets
  `REPEAT RANDOM` generate them. (Starter chop patterns per genre are a possible follow-up, recorded in the wishlist.)
- No sample-store orphan sweep; an unreferenced break WAV is left alone, as the sampler leaves its zones.
- No change to the existing phase-52 device-kind patch folders work.

## Constraints

- The audio callback must not lock, allocate or free on the hot path. The current break is published as one
  `Arc<[f32]>` (plus its markers) through an `ArcSwap`, exactly as a sampler patch or a RE-PLAYER sample is; retired
  `Arc`s free on the audio thread only when a swap retires the last reference.
- `DeviceKind` is a catalogue: every `match` over it is written out in full, so adding `Chopper` must fail to compile
  wherever a decision is owed. `DeviceKind::ALL` order is picker order.
- The save file is a contract: new fields are appended with serde defaults, and `SAVE_VERSION` moves for the new kind
  and its saved half.
- No font glyphs: any new symbol is an egui shape or ASCII text.
- One catalogue per kind of control. `SPEED` and `AMOUNT` are new controls with their own small catalogue (labels,
  tips, learn targets), not added to `Knob`; the slice/note mapping is derived from `Grid::steps_per_bar()`, never a
  hand-kept positional list.
- `SPEED` and `AMOUNT` are MIDI-learnable device-scoped `PerformanceTarget`s (like the sampler's `ZONE` and LFO
  controls); the shipped controller templates are not extended for them (the standing ruling for device-specific
  controls).
- Factory break content is licence-clean: CC0 or royalty-free with attribution recorded. Every break is decoded to
  mono at the engine rate and peak-normalised to `CEILING` before it ships; no copyrighted recordings (the Amen break as
  *recorded* is out — a royalty-free recreation is fine).

## Approaches considered

- **A special drum kit whose sixteen voices point into slices of one WAV.** Rejected. The drum machine is a step grid
  over a sixteen-voice bitmask with fixed one-shots; it has no per-slice rate, no note-length tail, no note-limited
  roll, and no natural home for `REPEAT RANDOM` + record. We would fight the drum model for the two features that *are*
  the chopper.
- **Extend the RE-PLAYER to be polyphonic and sliced.** Rejected. The RE-PLAYER is monophonic by design (one voice,
  newest-note-wins) and has no slice concept beyond `START`; making it polyphonic and sliced is a rewrite of it, which
  converges on the next approach while churning a working machine.
- **A new device kind reusing the sampler's parts (chosen).** `Voice::sample`, `Tone`, `AmpEnvSettings`, the two LFOs,
  `Sequencer`, the `PolySurface`/MIDI-effect seam, the ten-voice `PolyPlayer` runner, `row_env`/`row_lfo`, the roll and
  the sample browser are reused. The new parts are a slice table in place of the zone map, a speed multiplier in place
  of pitch tracking, a bar-marker import editor, the `REPEAT RANDOM` runner, and the break-bank picker. This leaves the
  existing samplers and the RE-PLAYER alone and uses the compiler's exhaustive `DeviceKind` checks to enumerate the
  integration points — the same shape the RE-PLAYER round used successfully.

## Design, as approved

### Device and catalogue

- `DeviceKind` gains `Chopper`; `name()` returns `"CHOPPER"`, and `ALL` gains it after `RePlayer`. Default device name
  is `"CHOPPER n"` via `default_name`.
- Capabilities (each a written-out arm): `has_kit` false, `has_patch` false, `has_roll` true, `has_lfos` true,
  `accepts_midi_fx` false, `enabled` same as every kind. Add `has_sample` true for `Chopper` — the RE-PLAYER's
  question, generalised: a kind whose sound is a stored WAV needs reloading on the first frame and on a rate change.
  `patch_folder` stays `None` (breaks are not zone patches; they live under a break-bank path, not `patches/`).
- A new `CHOPPER` publishes no break and is silent until one is loaded or a bank break is selected; the face reads
  `NO BREAK`.

### Engine: slice table, one break, ten voices

- New `acid-core` module (e.g. `chopper`) with the public `Chopper` machine the app's renderer owns, and the
  `ChopperMachine` `PolySurface` it runs. It reuses `Voice`, `Tone`, `AmpEnvSettings`, `lfo`/`Setting`, `PolySurface`,
  `PolyPatternFx`, `FxBridge`, `Sequencer` and the `PolyPlayer` runner — the poly counterpart of the RE-PLAYER's mono
  runner, so overlapping tails work and the newest-note-at-a-cell and owner rules are the sampler's.
- The machine holds one break: `sample: Arc<[f32]>` (empty when none), `bar_start_seconds`, `bar_end_seconds`, and a
  cached slice table. The table is **derived**, not hand-kept: for `grid` with `n = grid.steps_per_bar()`, slice `i` is
  `[start_i, start_{i+1})` over the bar span, where the span is `(bar_end - bar_start)` and `start_i = bar_start +
  i * span / n`. The last slice ends at `bar_end`. The table is rebuilt on grid change or marker change and cached; it
  never allocates per block.
- **Note → slice.** `note_on(midi)` computes `i = midi - base` (`base` = MIDI 36). If `i` is outside `0..n`, the note
  is ignored (inaudible, like an out-of-range note today). Otherwise the voice is struck with region = slice `i`'s
  span, no sustain loop.
- **Speed (repitch, no pitch tracking).** The break's native frequency is its own rate, so the voice plays the region
  at `root_hz * speed`, where `speed` ∈ `{0.5, 1.0, 2.0}` from the `SPEED` control. `note_at` receives that frequency,
  so `HALF` plays half speed (octave down), `DOUBLE` double speed (octave up). The MIDI note selects the slice and nothing
  else; `TUNING` and the per-device `TRANS` transpose shift the result as on the sampler family, but no key changes the
  slice. `SPEED` is sampled at note-on; changing it does not retune a sounding voice, matching the dial-restatement
  rule.
- **Tails.** A slice's region ends at the next slice boundary (the last at `bar_end`); the `ADSR` release fades the
  tail, and with ten voices a held tail overlaps the next slice's attack. There is no loop, no reverse.
- **LFOs, amp envelope, effects.** The 303 tone stage, `ADSR`, both LFOs and their `RETRIG` countdowns, the shared
  performance/transport semantics and track effects behave as on the sampler; `row_env`, `row_lfo` and `lfo_control`
  are reused. The chopper plays through the tone filter, so cutoff/resonance and the filter envelope remain audible on
  a break. The two track effect slots are audio effects (the chopper takes no MIDI effects, per `accepts_midi_fx`).
- **Sequence runner.** `PolyPlayer` runs `ChopperMachine` exactly as it runs `SamplerMachine`; the roll notes the
  player writes carry start cell, `u16` length (long notes across the bar, from the RE-PLAYER round), velocity and
  accent. Keyboard notes and sequence notes share the pool with the sampler's owner rules; stop/pause/panic cut or
  release as the sampler does.

### Bar-marker import editor

- Import goes through the existing sample browser (the same door family the RE-PLAYER uses), decoded whole (uncapped,
  as the RE-PLAYER's door), folded to mono at the engine rate, peak-normalised to `CEILING` (0.89), encoded mono i16 WAV
  and written under the break's data path with the source stem folded and a `-2`, `-3` suffix if taken.
- A **break card** (the RE-PLAYER's sample card, adapted) shows the whole waveform with two drag handles: `START`
  (bar start) and `END` (bar end). Both default to `0` and the sample's duration. The card shows the two marker times
  in seconds, a `LOAD` key, and `CLOSE`. Changes apply live and re-slice immediately; no draft/save dance. A decode or
  write failure lands on `PanelState::notice` with the existing import vocabulary.
- On song load the saved break name is read from its data path; a missing or undecodable break leaves the device
  silent with an empty sample and the face showing `MISSING` (the sampler's missing-file pattern). On a rate change the
  WAV is re-decoded at the new rate and republished with markers preserved in seconds and re-clamped.

### REPEAT RANDOM

- A toggle on the face (default off) plus an `AMOUNT` control (`0.0..=1.0`, default `0.25`). `AMOUNT` is the per-step
  mutation probability and the one randomise control — there is no coupling to the panel's density knob. At each bar
  wrap the panel observes the bar line (the same signal that lights the playhead) and re-rolls the **live** pattern;
  the stored bank pattern is never touched while the key is on.
- The re-roll is a seeded, deterministic per-step mutation (reuse `randomise::Rng`): each step, with probability
  `AMOUNT`, re-rolls to a fresh coin-flip gate and a random slice within `0..n`; with probability `1 - AMOUNT` it keeps
  its current gate and slice. At `AMOUNT = 0` nothing changes; at `1.0` every step re-rolls every bar. The slice choice
  is always inside the slice notes — the randomiser can only pick the notes that trigger a section. The live pattern
  carries over from bar to bar, so a low `AMOUNT` walks it gradually.
- The re-roll runs on the **UI thread**, exactly like the RANDOMISE key: it reads `AMOUNT`, mutates the live pattern and
  publishes it through `state.set_pattern(Arc::new(rolled))`, so song record / clip automation — which read
  `state.pattern()` — capture the evolution to the timeline. The audio thread reads the published snapshot as ever and
  allocates nothing; the stored bank pattern is the source of truth, and turning the toggle off commits the evolved live
  pattern into the bank — like a hand edit — so it saves.
- `AMOUNT` and the toggle are device state (atomics); the re-roll itself writes nothing into the bank or the save file.
  A re-roll is one `Pattern` copy plus one publish per bar on the UI thread, and `Pattern` is `Copy`, so it is a
  fixed-size copy, no heap.

### Break banks

- A break bank is a named set of breaks, each break a mono WAV plus `bar_start`/`bar_end` markers and a default grid.
  The chopper card gets a **break-bank picker** in the synth-bank idiom (`juno_banks`/`fm_banks`/`tx81z_banks`): a bank
  dropdown (genre) and a list of the bank's breaks; selecting a break loads its sample and markers into the device and
  marks the session dirty.
- **Factory banks** are bundled into the binary like the drum kits (`include_bytes!`) under a `breaks/<genre>/<name>.wav`
  layout with a metadata table (`break_banks.rs`, the shape of `kits.rs`): nine genres, eight breaks each, every break
  decoded to mono and peak-normalised to `CEILING`. Factory banks are read-only and never deleted or renamed (the synth
  bank rule).
- **User banks** are files under `<data>/breaks/`, imported through the sample browser door and listed after the
  factory banks; a player's break lands beside a taken name (the `free_file_name` rule). The picker lists
  starter/bundled banks first, then imported user banks, as the synth bank pickers do.
- Content sourcing is licence-clean (CC0/royalty-free); attribution for each break is recorded beside the metadata
  table. The Amen break ships only as a royalty-free recreation, never the Winstons recording.

### State and save contract

- `SharedState` gains the chopper half behind atomics/`ArcSwap`: the published break (`ArcSwap` of a named sound holding
  `Arc<[f32]>` plus `bar_start`/`bar_end`), `SPEED` (`AtomicU8`, the three-detent index), `REPEAT RANDOM`
  (`AtomicBool`), `AMOUNT` (`AtomicF32`). Tone knobs, `amp_env` and `lfos` reuse the existing per-device fields.
- `SavedDevice` gains an appended `#[serde(default)] pub chopper: SavedChopper` after `replayer`:
  ```
  pub struct SavedChopper {
      pub break_name: Option<String>,   // file name in the break data path
      pub bar_start: f32,               // seconds, default 0
      pub bar_end: f32,                 // seconds; 0.0 = whole sample, resolved to duration on load
      pub speed: u8,                    // 0..2 detent, default 1 (NORM)
      pub repeat_random: bool,          // default false
      pub amount: f32,                  // default 0.25
      pub lfos: [SavedLfo; LFOS],       // default flat
  }
  ```
  Every field defaults — `bar_end` to `0.0` (the whole sample, resolved to the decoded duration on load) — so a
  v46 document opens with no break, full-range markers, `NORM`, repeat-random off and flat LFOs. Tone knobs and the
  amp envelope stay in `SavedDevice::knobs`/`amp_env`, not duplicated here.
- `SAVE_VERSION` bumps **46 → 47**. The version note records the new kind, the appended chopper half, and the
  break-bank path. A v46 file opens; a v47 file is refused by older builds through the version check. The persist tests
  pin a v47 round trip and a v46 open.

### Face

- The face is the sampler's panel family without the patch/zone controls, exactly as the RE-PLAYER trimmed it, with the
  chopper's own controls:
  - **Tone row:** the six `Knob::ALL` dials in the first six cells; the seventh cell is `SPEED`, a three-detent
    stepper captioned `HALF`, `NORM`, `DOUBLE` (or a `SPEED` dial with those three detents) in its own small catalogue, drawn
    like the other row controls.
  - **`ADSR`, `LFO1`, `LFO2` boxes:** the sampler's shared `row_env`, `row_lfo` and `lfo_control` boxes, same cells
    and behaviour.
  - **Break heading:** the shared performance row's middle cell shows the break name, or `NO BREAK` / `MISSING`.
    Clicking it opens the break card (waveform + `START`/`END` markers + `LOAD` + `CLOSE`).
  - **`REPEAT RANDOM` and `AMOUNT`:** a toggle key and an amount dial in the performance band's upper row (the space
    the RE-PLAYER used for `REPITCH`/`RESTART`), both in the chopper control catalogue; `AMOUNT` is a `PerformanceTarget`.
  - **Roll:** `has_roll` true, the shared roll and mini preview. The chopper's roll offers only the slice rows — the
    `n = grid.steps_per_bar()` notes from `base` upward — so a note can only be placed on a section; the full-keyboard
    roll is not shown. The existing `NOTE LEN` field and long-note continuation marker apply. `ZONE`/`PATCH`, the patch
    card and the sampler edit card are not shown.
  - **Break-bank picker:** a bank dropdown (genre) and break list on the chopper's card (or a dedicated break-bank
    card reached from the face), in the synth-bank idiom; selecting a break loads it.
- Tooltips/tips catalogue gains entries for `SPEED`, `REPEAT RANDOM`, `AMOUNT`, `START`/`END` and the break-bank
  picker; the help card names them. The shared `LEARN` key is present as on every face.
- **MIDI learnability.** `SPEED`, `AMOUNT` and `REPEAT RANDOM` are device-scoped `PerformanceTarget`s and can be
  learned; the marker handles and the break-bank picker are not learnable targets.

### Book, tips and screenshot

- New guide page `docs/guide/src/36-the-chopper.md`, a line in `src/SUMMARY.md` under Part II after the RE-PLAYER, and
  a cross-reference from `18-a-rack-of-devices.md` naming `CHOPPER`. The page covers the face, slicing, `SPEED`
  (repitch, not stretch), `REPEAT RANDOM`/`AMOUNT`, the break card and the break-bank picker.
- Update `20-reference.md`'s device reference for the new kind; note in the roll pages that the chopper's roll shows
  only slice rows.
- `docs/guide/check.sh` gains pinned facts for the new face/caption, the slice rule and `SPEED`; gone-guards for any
  removed claim.
- New face screenshot captured through the README recipe (`docs/guide/src/img/README.md` gets its row), with a fresh
  `TAKKA_ACID_DATA_DIR`. Update `ui/tips.rs` and `ui/help.rs` wording and their tests.

### Tests that make it safe

- **Core (`acid-core/tests` and unit tests):**
  - `Chopper` plays a break through the ten-voice pool; slice `i` plays region `[start_i, start_{i+1})`; the last slice
    ends at `bar_end`; a note outside `base..base+n` is silent.
  - Slicing follows the grid: `1/16` yields 16 slices, `1/32` 32, `1/8T` 12; changing the grid re-slices; changing a
    marker re-slices; the table is derived and never a hand-kept list.
  - Speed: `NORM` plays native rate, `DOUBLE` an octave up, `HALF` an octave down; the MIDI note selects the slice and does
    not change pitch; `TUNING`/`TRANS` still shift; `SPEED` changes retune only at note-on.
  - Tails: a held slice rings past its cell while a second slice starts (two voices overlap); release fades via `ADSR`;
    no loop/reverse; newest-note and owner rules; stop/pause/panic.
  - `REPEAT RANDOM`: at each bar wrap the live pattern re-rolls with the seeded `Rng`; `AMOUNT = 0` changes nothing,
    `1.0` fully re-rolls; every rolled slice is inside the slice range; the stored pattern is unchanged; deterministic
    for a given seed/amount; the re-rolled pattern is what the song record reads.
  - `SavedChopper` round trip and serde defaults (v46 opens with no break, `NORM`, off, flat LFOs).
- **App (`tests/*_live.rs`, persist and renderer tests):**
  - `devices_live`: `CHOPPER` appears in the picker, adds as a device, has roll/LFOs and no kit/patch/MIDI effects;
    strip and device card name it.
  - `chopper_live`: face draws the six tone dials, `SPEED`, `ADSR`/LFO boxes, break heading, `REPEAT RANDOM`/`AMOUNT`
    keys; break card `START`/`END` handles and `LOAD` door; missing-break notice; roll shows only slice rows and edits a
    slice note; render path produces the expected slice at the expected speed through real blocks.
  - `break_banks_live`: the break-bank picker lists the nine factory banks and their eight breaks; selecting a break
    loads and marks dirty; factory banks are read-only; a user break lands beside a taken name.
  - `record`/`clip`/`song_edit`: a chopper clip records its slice notes through the note face's poly arms (extended with slice-trigger semantics, not pitch); `REPEAT RANDOM`'s re-rolled live pattern is what song record captures, and the stored bank pattern is unchanged after the pass.
  - `persist.rs`: v46 document opens with the default chopper half; v47 round trip saves break name, markers, speed,
    repeat-random, amount and LFOs; version pin updated.
  - `renderer`/`mixer`/`no_alloc`: `CHOPPER` has a render machine, receives keyboard/sequence notes and track effects,
    and the audio path still allocates nothing; break reload on rate change publishes the new-rate sample.
  - `docs/guide/check.sh`: all pins and gone-guards pass.

## Requirements recorded for the following phase (not this one)

These are the notes the next phase plans against; nothing here ships in this round.

- **REX import.** Reason opened *REX2 playback* to third parties (2012), so reading `.rex`/`.rx2` — decompressing the
  audio and reading the zero-crossing slice markers — is legitimate via open parsers; writing REX is not required and
  stays out of scope. The next phase converts an imported REX loop's slices into the chopper's slice table (writing the
  same `bar_start`/`bar_end`/grid fields a manual import sets) and plays it through the same machine. The slice table
  and marker fields this round are designed so a REX slice list can populate them directly.
- **Time-stretching.** Pitch-preserving tempo change, on top of this round's repitch `SPEED`. The licence-clean
  candidates are Signalsmith Stretch (`ssstretch`, MIT), SoundTouch (LGPL), and pure-Rust `wsola`; Rubber Band is GPL
  and excluded for shipping. The hard requirement is real-time safety with no allocation on the audio path, so the
  stretch is applied per-voice with a small fixed-size window. The likely shape is a `STRETCH` control (off / tempo
  match) that sets the playback rate while preserving pitch, plus `SPEED` continuing to repitch. The choice of library
  is pinned in that phase's plan, not here.
- **Wishlist:** starter chop patterns per genre, a configurable slice base note, and per-slice tuning are recorded as
  later ideas.

## What is left to the builder

- File and module placement for the new core machine (`chopper`), the app face/panel and the break-bank picker, and the
  exact face/card rects, `egui::Id`s and the `SavedChopper` write bits in the persist switches. No visibility refactor
  is needed: the sampler/replayer helpers (`PolyPlayer`, `PolySurface`, `Voice`, `Tone`, `Region`, `FxBridge`, the
  runner seam) are already `pub(crate)` and importable from a new `chopper` module.
- The mechanical `DeviceKind` integration is large and deserves its own plan task: the capability arms above, plus
  `audio/renderer.rs` (`Machine::of` and the `Machine::` dispatch methods), `midi/performance.rs` (`zone_count`,
  `algo_count` and the other `DeviceKind` arms), `record.rs`'s poly-note arms (which do pitch arithmetic), and the MIDI
  routing — the compiler's exhaustive matches enumerate each one, but each is a deliberate arm, never a `_`.
- The break card's waveform/start-end geometry and wording, settling on the existing card conventions; the `REPEAT
  RANDOM` bar-line hook location on the sequencer, so the re-roll precedes the first step of the next bar without
  disturbing the audio path.
- The break-bank metadata table shape and the attribution record for each factory break (the content itself is curated
  and normalised as part of this round; the builder wires the table and the normalisation check).
- All player-facing decisions are settled: `SPEED`, `AMOUNT` and `REPEAT RANDOM` are MIDI-learnable device targets with
  the shipped templates unchanged; `SPEED` defaults to `NORM`; `REPEAT RANDOM` defaults off; the slice base note is MIDI
  36.
