# Round 1 — the vocoder

The first (and only) round of phase 44: a vocoder, the rack's first effect with a second, band-analyzed input. The
**carrier** is the device the effect is inserted on (the player plays chords on it); the **modulator** is a per-slot
source, built in three stages in this order — **sample** (a looped recording), **device-sidechain** (another track's
output, through the compressor's key seam), and **self** (the device's own output). The genuinely new DSP is one
16-band filter bank and its envelope followers; the slot shape, the sidechain card, and the sample loader are all
reuse.

## Intent, and why

The rack has every effect *except* the one that makes a synth "talk". A vocoder splits both its carrier and its
modulator through the same bank of band-pass filters and drives each carrier band by the modulator's envelope in that
band, so a held chord is articulated by a voice, a beat, or its own spectral shape. It is an **insert** effect — it
replaces the carrier, it does not sit beside it — because a vocoded signal *is* the carrier, shaped; a send copy next
to the dry would be two carriers at once.

This is the first effect with a second *audio* input, not just a second *detector* input. The compressor's key is a
peak follower reading one slice; the vocoder runs a whole signal through its own band bank. Stage 2 is therefore the
one genuinely new routing — a per-band version of the compressor's key — and it reuses the compressor's sidechain
seam, while stage 1 reuses the sampler's WAV load/resample seam. Stage 3 is the free gift those two make possible.

## Goals

- A new `EffectKind::Vocoder` in the effects catalogue (appended at index 12, the 13th kind), pickable in the picker,
  on a track or the rack's slots, `INSERT`-only (a vocoder replaces the carrier, so `routable` is false — the `Pump`
  move).
- A new `acid-core::effects::vocoder` module: a `ModSource` catalogue (SELF / SAMPLE / DEVICE), a 16-band filter bank
  with envelope followers, and a `Vocoder` engine implementing [`crate::effect::Effect`] — mono in, stereo out,
  nothing allocated after `new`.
- Three modulator sources, delivered as three tasks in order: **sample** (a looped `Arc<[f32]>` per slot), **device**
  (the mixer's existing key slice, chosen through the reused sidechain card), **self** (the effect's own input).
- The face: three knobs — `SOURCE`, `MIX`, `SHIFT` — and one `MOD` door key that opens the sidechain card for
  `DEVICE` and the file picker for `SAMPLE`. All three knobs ride the existing `EffectKnob` learn seam (no new learn
  target, no template change).
- The sample is saved by name in the slot (the sampler's imported-sample pattern); a missing sample is a `notice`
  with a silent modulator. This is a `SAVE_VERSION` bump, pinned in `tests/persist.rs`.
- The guide documents the vocoder (a new page, `33`), and `check.sh` pins a fact that would fail if it vanished.

## Non-goals

- No transport-synced sample, no one-shot, no freeze/hold. Stage 1's sample **loops the whole file**, always-on while
  the slot is on. Transport-sync retrigger and a freeze control are the natural stage-1 refinements and wait for their
  own round.
- No per-band *editing* — no band-count knob, no per-band gain/pan, no loop-point editor. Band count is the fixed 16;
  a loop-point editor is the sampler's job, not the vocoder's.
- No stereo modulator: the modulator is analysed mono (the key slice and the sample are both mono), exactly as the
  sampler folds its files and the compressor's key is a mono slice.
- No bundled factory modulator sample for stage 1. `SOURCE` launches at `SELF`, so a fresh vocoder is audible with
  nothing loaded; a factory sample is a possible later nicety, not this round's.

## Anti-goals (what would make this wrong)

- A vocoder that lets the carrier be swallowed: each band's envelope is level-matched so the vocoded sum holds the
  carrier's own level, and `MIX` blends the dry carrier back in. A vocoded result at half the carrier's level is the
  classic bug this round must not ship.
- Three `EffectKind`s (`VocoderSample`/`VocoderDevice`/`VocoderSelf`) where one kind with a `SOURCE` knob is the lean.
  The source is a saved knob position; a second or third kind renumbers the catalogue for nothing and triples every
  written-out `match` arm.
- A second sidechain: the vocoder's `DEVICE` source writes the *same* `slot.sidechain()` byte and opens the *same*
  `sidechain_card` as the compressor, so a keyed compressor and a keyed vocoder cannot disagree about what a device
  number means. A new `VocoderSource` field beside `sidechain` would be the "hidden setting" bug the sidechain
  repair (`a_live_source`) exists to kill.
- A `SOURCE=SAMPLE` slot with no sample that crashes or hangs the render path: it is a `notice` and a silent
  modulator, and the dry half of `MIX` still passes. An allocation or a lock on the audio path is the same standing
  anti-goal (`tests/no_alloc.rs`).
- A `_` arm in any `match` over `ModSource`, `EffectKind`, or the mixer's `Engine`. All three are written out, so a
  new source or kind fails to compile where a decision is owed.
- A save-file change without a `SAVE_VERSION` bump: `SavedSlot` gains a `sample` field, so the version moves (42 → 43)
  and `tests/persist.rs` pins the new bytes.

## Constraints and current shape

- `EffectKind` is a macro catalogue in `acid-app/src/effects.rs`: `ALL: [EffectKind; 12]`, `label`/`knobs`/`switches`/
  `launch`/`says`/`is_midi`/`resets_knobs`/`routable` all generated, `index`/`from_index` derived. **The order is a
  save-file fact**; appending `Vocoder` makes `ALL` thirteen long and needs no renumber. `EffectSlot::play_routing` in
  `state.rs` is a written-out match (`Pump => Routing::Insert`, all others `self.routing()`); `Vocoder` joins it as
  `Routing::Insert`.
- The effect contract is `acid_core::effect::{Effect, EffectCtx, EffectParams}`: `EffectParams { on, knobs: [f32; 6],
  switches: [bool; 2] }`, `EffectCtx { key: &[f32], beat: Beat }`. The mixer's `Engine` enum (one arm per kind) is in
  `audio/mixer.rs` with written-out matches in `kind`/`is_delay`/`set`/`process`/`is_silent`/`clear`/`take_line` and a
  `build_engine` constructor. `EffectCtx { key, beat }` is built once a block in `Engine::process` and the `key`
  slice is handed to *every* effect's `process`; only the compressor reads it today.
- The compressor's sidechain (phase 14): `EffectSlot.sidechain: AtomicUsize` (device number, `0` = SELF) and
  `key_pre: AtomicBool`, written by `ui/sidechain_card.rs`; the mixer's `Taps::key_for` resolves the slice per block
  (double-buffered, one block of latency) and `state::a_live_source` repairs a dead or self-referential number to `0`.
  The vocoder's `DEVICE` source reads that same `ctx.key` slice.
- The sampler's load (stage 1's seam): `wav::decode` → mono fold → resample to engine rate → `Arc<[f32]>` in a
  `Zone`, published through `SharedState.patch: ArcSwapOption<Patch>`. The vocoder's per-slot sample is a single
  `Arc<[f32]>` held by its engine, refreshed from a per-slot `ArcSwap` when the pointer changes — no per-block
  decode, no per-block allocation.
- `EffectSlot` (in `state.rs`) is a plain struct of atomics (`kind`, `routing`, `sidechain`, `key_pre`, `on`,
  `knobs: [AtomicF32; 6]`, `switches: [AtomicBool; 2]`). It gains one `ArcSwap` field for the sample.
- `persist.rs::SavedSlot { kind, routing, sidechain, key_pre, on, knobs, switches }`; `SAVE_VERSION = 42`. A
  `sample: Option<String>` field on `SavedSlot` is a format change → bump to 43. The data dir (`data_dir()`) already
  holds per-machine subdirs (`fm`, `juno`, `tx81z`, `kits`, `patches`); the vocoder's sample store follows that
  pattern.
- The learn catalogue is `midi::performance::PerformanceTarget`, with `EffectKnob { scope, index }`, `EffectSwitch
  { scope, index }` and `EffectOn { scope }`. Every effect's knobs are already learnable through `EffectKnob` — the
  vocoder's three knobs are indices 0/1/2, so **no new learn target and no template change**.
- The guide is `docs/guide`: the next page is `33-the-vocoder.md`, in `SUMMARY.md` Part II after `32-the-tx81z.md`,
  cross-referenced from `25-the-effects.md`.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`. Live tests drive `draw_panel` through real egui frames (`tests/*_live.rs`), the shared
  harness in `tests/common/mod.rs`.

## Approaches considered

### The band count (the "decision, not a guess")

A vocoder's CPU is not the binding constraint — the bank is pre-allocated at `new` (a biquad or two per band) and
even 20 bands is a few hundred arithmetic ops per sample. The real trade is speech clarity vs. character.

- **10 bands** — the vintage lo-fi count; consonants smear. Best as a gritty filter/texture.
- **16 bands** — the studio classic; formants resolve, speech is clearly intelligible. Log-spaced ~80 Hz–8 kHz.
- **20 bands** — maximally clear, but the bank starts to read "clean digital" rather than "acid".

**Decision (2026-12-23): 16 bands**, log-spaced 80 Hz to 8 kHz, a code constant — not a knob.

### The face (the decision the player owns)

The slot gives a kind three knobs + two spare keys, and the brief names three controls. The open question was how the
"which sample / which device" door works.

- **Option A — one `MOD` door (chosen).** `SOURCE` (detent, 3-way) / `MIX` / `SHIFT` for the knobs; one spare key,
  the compressor's `SC` door generalized, lit when a source is set. `SOURCE=DEVICE` opens the sidechain card;
  `SOURCE=SAMPLE` opens the file picker; `SOURCE=SELF` is dark.
- **Option B — two doors, `SC` + `SMPL`.** Both drawn, only the relevant one lit. Rejected: the `SOURCE` knob already
  disambiguates, so a second door is redundant.

**Decision (2026-12-23): Option A.** Captions `SOURCE` / `MIX` / `SHIFT` (the player delegated the captions). The
three knobs are learnable through the existing `EffectKnob` seam (indices 0/1/2); the door is not, same as the
compressor's `SC` key.

### The sample's playback (stage 1)

The vocoder is an always-on insert, so the modulator has to be sounding continuously — a plain one-shot dies.

- **Loop the whole file (chosen).** Always-on while the slot is on, off = silence. Covers both a held vowel (voice)
  and a drum loop (beat).
- **Transport-synced (deferred).** Retrigger at the bar line; the beat-locked refinement.
- **One-shot / held-preview (deferred).** Needs a freeze control; out of scope.

**Decision (2026-12-23): loop the whole file.** Transport-sync and freeze are recorded as non-goals.

### One kind vs. three (and the rest)

**One `EffectKind::Vocoder`** with the source in the `SOURCE` knob — not three kinds. The carrier level is `MIX`
plus per-band level normalization (internal, no extra knob). The sidechain source reuses the compressor's
`sidechain_card` and the existing `sidechain`/`key_pre` bytes. All three are the player's confirmed calls.

## The design, as decided

*The player ruled (2026-12-23): **16 bands** (log-spaced 80 Hz–8 kHz, a constant), the face is **`SOURCE` / `MIX` /
`SHIFT` + one `MOD` door** (Option A), the sample **loops the whole file** (transport-sync and freeze deferred), and
**one `EffectKind::Vocoder`** with the source carried by the `SOURCE` knob. `MIX` plus per-band level normalization
answers "the carrier isn't swallowed"; `DEVICE` reuses the compressor's sidechain card and bytes; `SELF` is the
effect's own input. The three knobs are learnable through the existing `EffectKnob` seam (no new target, no template
change).*

### Task 1 — the vocoder core: `ModSource` + the 16-band `Vocoder` (acid-core)

- New module `rust/crates/acid-core/src/effects/vocoder.rs` (registered `pub mod vocoder;` in `effects/mod.rs` and
  re-exported at the crate root in `lib.rs`'s `pub use effects::{ … }` list, so the mixer reads
  `acid_core::vocoder::{Vocoder, ModSource}`).
- `ModSource` — a 3-variant catalogue: `Own` (label `SELF`), `Sample` (label `SAMPLE`), `Device` (label `DEVICE`),
  with `ALL: [ModSource; 3]` in that order, `index()`, `from_index(u8)`, `label() -> &'static str`, and
  `from_position(f32) -> ModSource` (a detent over 3, like the chord's `TYPE`). `Own` is the launch and the
  `EffectSlot` default.
- `pub const BANDS: usize = 16;` and the band centres: log-spaced from `LO_HZ = 80.0` to `HI_HZ = 8000.0`
  (`band_centres() -> [f32; BANDS]`), each band a 2nd-order band-pass biquad — one bank of 16 for the modulator's
  analysis, one of 16 for the carrier's synthesis, plus 16 one-pole envelope followers. All laid out at `new`.
- `Vocoder` — the engine: `new(sample_rate)`, `set(on: bool, source: ModSource, mix: f32, shift: f32)`,
  `set_sample(Option<Arc<[f32]>>)` (swap the looped modulator + reset the playhead),
  `process(input: &[f32], key: &[f32], out_l: &mut [f32], out_r: &mut [f32])`, `is_silent()`, `clear()`. `process`
  picks the modulator slice by `source` — `Own` → `input`, `Device` → `key` (empty is a silent modulator), `Sample`
  → the looped internal sample (a playhead that wraps; `None` is a silent modulator) — analyses it into 16 envelopes,
  applies `SHIFT` by moving the *analysis* centres (±1 octave, `MAX_SHIFT_OCTAVES = 1.0`), and synthesises
  `out = vocoded * mix + input * (1.0 - mix)`, level-matched so the vocoded sum holds the carrier's level. `off` is
  exact silence; `is_silent` is the quiet counter every engine here has.
- The trait methods delegate to the inherent ones, as the compressor's do: `impl Effect for Vocoder` maps
  `p.knobs[0] → ModSource::from_position`, `p.knobs[1] → mix`, `p.knobs[2] → shift`, and `process` passes `ctx.key`.

*Interfaces:* `ModSource { Own, Sample, Device }` (+ `ALL`/`index`/`from_index`/`label`/`from_position`), `BANDS`,
`band_centres`, `Vocoder` (+ `new`/`set`/`set_sample`/`process`/`is_silent`/`clear`), `MAX_SHIFT_OCTAVES`. Tests
(inline, scoped to the module): `BANDS == 16` and the centres are log-spaced, monotonic, within `[LO_HZ, HI_HZ]`; a
modulator at one band's centre lights that band and not its neighbours; the vocoder renders non-silence for a static
modulator and exact silence when off; `Sample` loops (the playhead wraps); `Device` follows the key and not the
input; `Own` follows the input; `SHIFT` moves a modulator from band *n* to *n+k*; `ModSource::from_position` maps the
three detents.

### Task 2 — stage 1 (plumb): `EffectKind::Vocoder`, the `Engine`, the per-slot sample, and the mixer

- `acid-app/src/effects.rs`: the `Vocoder` catalogue entry — `label: "VOCODER"`, `knobs: ["SOURCE", "MIX", "SHIFT",
  "", "", ""]`, `switches: [None, None]` (the `MOD` door is a *door, not a state*, like the compressor's `SC`, so it
  is drawn specially in Task 3), `launch: [ModSource::Own.index() as f32 / 2.0, 0.75, 0.5, 0.0, 0.0, 0.0]` (`SOURCE`
  at `SELF`, `MIX` three-quarters wet, `SHIFT` at no shift), a one-sentence `says`, `is_midi: false`,
  `resets_knobs: false`, `routable: false`. Bump the `ALL` length `12 → 13`.
- `acid-app/src/state.rs`: `EffectSlot::play_routing` gains `EffectKind::Vocoder => Routing::Insert`; `EffectSlot`
  gains the sample handle `sample: ArcSwap<Option<Arc<[f32]>>>` (or the equivalent `ArcSwapOption`), with
  `sample() -> Option<Arc<[f32]>>` and `set_sample(Option<Arc<[f32]>>)` accessors — UI writes, the mixer reads.
- `acid-app/src/audio/mixer.rs`: `Engine::Vocoder(Vocoder)` in the enum, in `kind`, `is_delay`, `set`, `process`,
  `is_silent`, `clear`, `take_line`, and `build_engine` (`EffectKind::Vocoder => Some(Engine::Vocoder(Vocoder::new(
  sample_rate)))`). The mixer refreshes the engine's sample from the slot's `sample()` when the `Arc` pointer changes
  (an `Arc::ptr_eq` check), calling `set_sample` — no per-block allocation.
- `acid-app/src/persist.rs`: `load_vocoder_sample(path: &Path, sample_rate: f32) -> Result<Arc<[f32]>, WavError>`
  (or the error type `wav` already exposes) — `wav::decode` → mono fold → resample, the sampler's seam with no
  zone/key-map measurement. (The file-picker caller lands in Task 3; the function is pinned here so Task 3's UI and
  Task 6's save share it.)

*Interfaces:* `EffectKind::Vocoder`, `Engine::Vocoder`, `EffectSlot::sample`/`set_sample`,
`persist::load_vocoder_sample`. The compile error from every unwritten `match` arm is the acceptance test; the picker
shows `VOCODER` (13 kinds) and a fresh `EffectSlot::new(EffectKind::Vocoder)` launches at `SOURCE=SELF`, `MIX 0.75`,
`SHIFT 0.5`. Tests: picker count, launch positions, engine build, sample set/read round-trip, `play_routing(Vocoder)
== Insert`.

### Task 3 — stage 1 (face + sample UI): three knobs, the `MOD` door, the file picker

- `acid-app/src/ui/mixer_panel.rs`: the vocoder column — `SOURCE` (a detent knob over `ModSource::ALL`, reading the
  shared slot knob like the delay's `TIME` detent), `MIX`, `SHIFT`, and the `MOD` door (a *door and a light*, the
  compressor's `SC` key pattern: lit when `SOURCE=SAMPLE` has a sample or `SOURCE=DEVICE` is keyed; a click opens the
  right thing). Ids `mix-vocoder-source`, `mix-vocoder-mod` etc., the slot's own ids.
- `acid-app/src/ui/tips.rs`: `Control` entries `VocoderSource`, `VocoderMix`, `VocoderShift`, `VocoderMod` (the door
  tip names what it opens, and names the source track or "no sample" when it is dark).
- `acid-app/src/main.rs`: the `MOD` door's `SOURCE=SAMPLE` click opens the rfd file dialog (dialogs live in `main`),
  calls `persist::load_vocoder_sample`, and writes `slot.set_sample(...)`; a decode failure is a `notice`. `SOURCE=
  SELF` leaves the door dark and inert; `SOURCE=DEVICE`'s wiring is Task 4's (an interim arm, commented).
- `acid-app/src/ui/mod.rs`: route the door's click to the file picker request for `SAMPLE` (and the sidechain picker
  for `DEVICE` in Task 4).

*Interfaces:* the three knobs write the shared slot knobs (indices 0/1/2), learnable via the existing `EffectKnob`
target — no new `PerformanceTarget`. Live tests: `tests/vocoder_live.rs` — pick `VOCODER`, the three knobs write the
knob atomics with the face captions, `SOURCE` steps `SELF → SAMPLE → DEVICE` and wraps, the `MOD` door opens the file
picker, and a load sets `slot.sample()`.

### Task 4 — stage 2: the device-sidechain modulator

- `acid-app/src/ui/mixer_panel.rs` + `acid-app/src/ui/mod.rs`: `SOURCE=DEVICE` makes the `MOD` door open the
  *existing* `sidechain_card` — the compressor's `SlotTarget`/`sidechain_picker` seam, writing the same
  `slot.set_sidechain()`/`set_key_pre()`. No new card, no new byte: the vocoder's `DEVICE` source is the compressor's
  key, band-analysed.
- The mixer needs nothing new: the `key` slice is already built and passed in `EffectCtx.key`; the core's `Device`
  arm already reads it. The only wiring is the face's door → sidechain card.

*Interfaces:* the `MOD` door opens `state.sidechain_picker` (reuse); `slot.sidechain()`/`key_pre()` are the same
bytes the compressor reads. Live tests: `SOURCE=DEVICE`, the `MOD` door opens the sidechain card listing `SELF` +
tracks; picking a track writes `slot.sidechain()`; a render proves the vocoder follows the keyed track and not the
carrier. The compressor's own sidechain is untouched.

### Task 5 — stage 3: the self modulator

- The DSP is already in the core (`Own` → `input`); this task makes `SOURCE=SELF` first-class on the face: the
  `MOD` door is dark and inert (nothing to pick), and the tip says the vocoder listens to its own sound.

*Interfaces:* no new state; the face's `SOURCE=SELF` state is read back from the shared knob. Live test: `SOURCE=
SELF` renders non-silent, and the rendered spectrum differs from `MIX=0` bypass — self-modulation shapes the carrier
(a band at the carrier's fundamental is attenuated relative to the neighbours), pinning that `Own` is not a silent
arm.

### Task 6 — the save file

- `acid-app/src/persist.rs`: `SavedSlot` gains `sample: Option<String>` (the sample's name, resolved from the
  vocoder sample store in the data dir — `data_dir().join("vocoder")` — the `fm`/`juno`/`tx81z` pattern); a
  `SAVE_VERSION` bump 42 → 43 with the migration doc line; save reads `slot.sample()`'s name, load resolves it and
  calls `set_sample` (a missing file is a `notice` and `None`, not a crash and not a silent save). The data-dir
  sample store is written when a sample is loaded (Task 3's load copies/records the file beside a taken name, never
  overwriting, the `import_*` pattern).
- `tests/persist.rs`: version pin → 43, the `SavedSlot` literals gain the default `sample`, and a round-trip test
  (slot sample name survives save/load; a missing name loads `None` with a notice).

*Interfaces:* `SavedSlot.sample`, `SAVE_VERSION = 43`, the `vocoder` sample-store dir. Tests pin the new bytes and
the round-trip.

### Task 7 — the book, templates, and gates

- Guide: new page `docs/guide/src/33-the-vocoder.md` (Part II after `32-the-tx81z.md`, cross-referenced from
  `25-the-effects.md`), a line in `SUMMARY.md`, a screenshot (`vocoder-face.png`, via the capture recipe, fresh
  `TAKKA_ACID_DATA_DIR`), and a row in `img/README.md`. `check.sh` pins a fact (the kind caption `VOCODER`, the three
  knob captions, `SELF`/`SAMPLE`/`DEVICE`, the looped sample).
- `midi/templates.rs`: no change — the three knobs ride `EffectKnob` (indices 0/1/2), which the templates already
  map; confirm no new mapping is emitted.
- Gates green end to end; `pgrep -x takka-acid` empty at the end.

## What is left to the builder

The exact biquad topology (a single 2nd-order band-pass per band, or a steeper cascade) and the envelope follower's
smoothing time; the 16 band-centre frequencies (log-spaced from 80 Hz, pinned by the `band_centres` test); the
`ModSource` variant names (`Own`/`Sample`/`Device`) and the exact `says` sentence; the `MOD` door's caption and id;
the vocoder sample store's directory name and the `load_vocoder_sample` error type; the exact `check.sh` fact
wording. The builder authors none of the decisions above — band count, face, source order, save-file shape — those
are pinned.

## Review focus

- Every `match` over `EffectKind` and the mixer's `Engine` has a `Vocoder` arm written out (no `_`, no `false`
  fallback); `ALL` is thirteen long and the picker shows `VOCODER`.
- The `DEVICE` source writes `slot.sidechain()`/`key_pre()` and opens the *same* `sidechain_card` as the compressor;
  there is no second source field, and `a_live_source`'s repair still governs what a number means.
- The `Sample` source loops in the engine (a playhead + `Arc<[f32]>`), and a `None` sample is silence plus the dry
  half of `MIX` — never an allocation, a lock, or a crash on the render path (`tests/no_alloc.rs`).
- The vocoded output is level-matched to the carrier (the "not swallowed" anti-goal), and `MIX=0` passes the input
  through while `off` is exact silence — the two are not confused.
- `SOURCE` is a detent over `ModSource::ALL` and `MIX`/`SHIFT` are `0…1`; no knob's meaning depends on a hand-kept
  positional list (the `ModSource` catalogue is the one list).
- `SAVE_VERSION` is 43 and `tests/persist.rs` pins the new bytes; a saved sample that is missing on load is a
  `notice`, not a failed load.
- `tests/fm_banks.rs`/`tests/juno_banks.rs`/`tests/tx81z_banks.rs` and the existing effect tests pass unchanged; the
  compressor's sidechain and the sampler's loader are untouched.

## Tasks

- [x] **Task 1: the vocoder core** — `acid-core::effects::vocoder` (`ModSource`, 16-band `Vocoder`); gates green.
- [x] **Task 2: stage 1 plumb** — `EffectKind::Vocoder`, `Engine::Vocoder`, the per-slot sample, the mixer,
  `persist::load_vocoder_sample`; gates green.
- [x] **Task 3: stage 1 face + sample UI** — three knobs, the `MOD` door, the file picker, tips, `tests/vocoder_live.rs`;
  gates green.
- [x] **Task 4: stage 2, the device-sidechain modulator** — the `MOD` door opens the reused `sidechain_card`, key
  routing; gates green.
- [x] **Task 5: stage 3, the self modulator** — `SOURCE=SELF` on the face; the self-modulation live test; gates green.
- [x] **Task 6: the save file** — `SavedSlot.sample`, `SAVE_VERSION` 43, the sample store, `tests/persist.rs` pins;
  gates green.
- [x] **Task 7: the book, templates, and gates** — `33-the-vocoder.md`, screenshot, `check.sh`; all four gates green.

## Progress

- **Design approved (2026-12-23).** The player ruled: **16 bands** (log-spaced 80 Hz–8 kHz, a constant); the face is
  **`SOURCE` / `MIX` / `SHIFT` + one `MOD` door** (Option A, the compressor's `SC` door generalized — `SOURCE=DEVICE`
  opens the sidechain card, `SOURCE=SAMPLE` the file picker, `SOURCE=SELF` dark); the sample **loops the whole file**
  (transport-sync and freeze deferred); and **one `EffectKind::Vocoder`** with the source in the `SOURCE` knob.
  `MIX` + per-band level normalization answers "the carrier isn't swallowed"; `DEVICE` reuses the compressor's
  sidechain card and the `sidechain`/`key_pre` bytes; `SELF` is the effect's own input. The three knobs are learnable
  through the existing `EffectKnob` seam (no new target, no template change). `SAVE_VERSION` 42 → 43 for the per-slot
  sample reference. No code written yet — the tasks above begin.

- **Task 1 — the vocoder core (2026-12-23).** Added `rust/crates/acid-core/src/effects/vocoder.rs` (`pub mod vocoder;` in
  `effects/mod.rs`, re-exported at the crate root for `acid_core::vocoder::{Vocoder, ModSource}`). `ModSource { Own, Sample,
  Device }` with `ALL`/`index() -> u8`/`from_index(u8)`/`label()`/`from_position(f32)` (detent over three, `Own` default);
  `BANDS = 16`, `LO_HZ = 80.0`, `HI_HZ = 8000.0`, `MAX_SHIFT_OCTAVES = 1.0`, `band_centres()` log-spaced; two 16-band RBJ
  constant-0 dB-peak biquad banks (Q 4.0) and 16 one-pole envelope followers (20 ms), all laid out at `new`. `Vocoder` has
  `new`/`set`/`set_sample`/`process`/`is_silent`/`clear` and `impl Effect` delegating to them (`knobs[0..3]` = SOURCE / MIX /
  SHIFT, `ctx.key` as the `Device` modulator). `SHIFT` retunes the *analysis* centres by `(shift - 0.5) * 2` up to ±1 octave;
  level matching is per-band noise-bandwidth compensation (`1/sqrt(π f0 / (Q fs))`) normalised by the strongest compensated
  envelope, so a tone modulator passes the carrier's band at carrier level and a broadband modulator keeps the bank's own
  gain. `off` writes exact zeros; `is_silent` uses the `SILENT_RUN = 512` counter; `Sample` loops the whole `Arc<[f32]>` and
  wraps its playhead (`set_sample` resets it, `None`/empty is silent); a `Device` key shorter than the block is a silent
  modulator. Inline tests in the module (9): band count/centres, one-band modulator lighting only its band, static modulator
  non-silence at carrier level, exact silence off, sample loop/wrap/no-sample, `Device` follows key not input and ignores an
  empty/short key, `Own` follows input not key, `SHIFT` moves a band-8 tone to band 6 / band 10 for ±2 bands, and
  `ModSource` detents/index round-trip. Gates: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets --
  -D warnings` passed, `cargo fmt --check` passed.

- **Task 2 — stage 1 plumb (2026-12-23).** Added `EffectKind::Vocoder` at index 12 (13 kinds): `VOCODER`, knobs
  `SOURCE/MIX/SHIFT`, `switches: [None, None]` (the `MOD` door is a door, not a state), launch `[0.0, 0.75, 0.5, 0, 0, 0]`
  (`SOURCE=SELF`, `MIX 0.75`, `SHIFT 0.5`), non-MIDI, non-resetting, `routable: false`. `EffectSlot` gained
  `sample: ArcSwap<Option<Arc<[f32]>>>` with `sample()`/`set_sample()`; `play_routing` writes `Vocoder => Insert` beside
  `Pump`. `Engine::Vocoder(Vocoder)` has written-out arms in `kind`, `is_delay`, `set`, `process`, `is_silent`, `clear`,
  `take_line` and `build_engine`; the mixer remembers the slot's sample `Arc` per strip and rack slot, compares with
  `Arc::ptr_eq`, and calls `set_sample` only on a pointer change (resetting the remembered pointer when an engine is
  rebuilt), so a block never resets the loop or allocates. `persist::load_vocoder_sample(path, sample_rate)` decodes
  through `wav::decode` (mono fold + resample) and refuses a missing/unreadable file as `WavError::Unsupported
  { what: "unreadable file" }`; the `mixer_panel` row match got a written-out `Vocoder` arm drawing the plain three-knob
  row until Task 3 adds the `MOD` door. Rulings: the launch denominator is `ModSource::ALL.len() - 1` rather than a literal
  `2.0` (one catalogue length), and `load_vocoder_sample` stays on `WavError` with a read error in the decoder's
  vocabulary. Tests: `effects.rs` catalogue pin/launch/`ALL == 13`, `state.rs` `play_routing(Vocoder) == Insert` and sample
  round-trip, `mixer.rs` engine build + refresh pointer, `tests/mixer_live.rs` picker count 13 (10 non-MIDI on global/drums),
  `tests/persist.rs` `load_vocoder_sample` resample + refusal. Gates: `cargo test --workspace` passed, `cargo clippy
  --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed.

- **Task 3 — stage 1 face + sample UI (2026-12-23).** `mixer_panel.rs` replaced the Task 2 placeholder with
  `draw_vocoder_row`: `VocoderKnob` (`Source`/`Mix`/`Shift`, ids `mix-vocoder-source`/`mix-vocoder-mix`/`mix-vocoder-shift`)
  reads and writes the slot's knobs 0/1/2, `SOURCE` snapping on release to the `ModSource::ALL` detents and showing the
  catalogue's label in its value text; `MIX`/`SHIFT` are plain 0…1. The `MOD` door (`mix-vocoder-mod`, the compressor's `SC`
  pattern) is dark/inert for `SELF`, lit for `SAMPLE` with a sample loaded and for `DEVICE` keyed, and its detail line names
  the track or says "no sample loaded". `tips.rs` gained `VocoderSource`/`VocoderMix`/`VocoderShift`/`VocoderMod`.
  `ui/mod.rs` added `PanelState::vocoder_sample_request: Option<SlotTarget>` and `open_vocoder_mod` routing `SAMPLE` to that
  request (with the written-out `DEVICE` arm left for Task 4). `main.rs` added `apply_vocoder_sample_request`: it opens the
  `rfd` WAV dialog (decoder's own filter), decodes via `persist::load_vocoder_sample` at `sample_rate()`, writes
  `slot.set_sample(Some(sample))`, marks the session dirty and notices the file; a missing rate or decode failure is a
  `notice`, and a cancelled dialog writes nothing. Tests: `tests/vocoder_live.rs` (6, through the shared harness): pick
  `VOCODER` from the effect picker; the three face captions plus `MOD` on both rows and dragging `MIX`/`SHIFT` writes only
  that slot's knobs 1/2; `SOURCE` steps `SELF → SAMPLE → DEVICE` and back to `SELF` on its detents; the `MOD` door is inert
  for `SELF` and requests the file picker for `SAMPLE`; the tip says "no sample", "Sample loaded" and the keyed track name;
  a decoded WAV on the requested slot lands in `slot.sample()`. Ruling: `ModSource::from_position` (Task 1) clamps at the
  ends rather than wrapping past them, so the face's detent clamps like the delay's synced `TIME`; the test proves the full
  ring by dragging back from `DEVICE` through `SAMPLE` to `SELF` (cost if wrong: an overshoot-wrap would need a new
  detent rule in Task 1's catalogue, not a Task 3 face hack). Gates: `cargo test --workspace` passed (154 test binaries ok),
  `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed.

- **Task 4 — stage 2: the device-sidechain modulator (2026-12-23).** `ui::open_vocoder_mod`'s `ModSource::Device` arm now
  calls `state.put_cards_away()` and sets `state.sidechain_picker = Some(target)` — the compressor `SC` key's own route — so
  the `MOD` door opens the existing `sidechain_card` with no new card and no new byte. The card's row write in
  `ui::draw_panel` sets the same `slot.set_sidechain()` (and its `PRE`/`POST` key the same `slot.set_key_pre()`) the
  compressor reads, `mixer::Taps::key_for` resolves it through `a_live_source`, and `EffectCtx.key` reaches the vocoder's
  `Device` arm; `audio/mixer.rs`, `state.rs`, `persist.rs` and the compressor's own sidechain were untouched. `mixer_panel.rs`
  needed no change: Task 3's `MOD` door already lights on `effect.sidechain() != 0` and names the keyed track for `DEVICE`.
  Tests added to `tests/vocoder_live.rs`: `the_mod_door_opens_the_sidechain_card_for_device` (DEVICE opens the picker on the
  slot and the painted card lists `SELF` + `ACID 2`/`ACID 3`, not the slot's own `ACID 1`),
  `picking_a_track_keys_the_vocoder_through_the_shared_sidechain_byte` (a row click writes `sidechain() == 2`, closes the
  card, marks dirty, and the door's tip names `ACID 2`), and
  `a_device_keyed_vocoder_follows_the_keyed_track_and_not_the_carrier` (a full mixer render: `SOURCE=DEVICE`, `MIX=1`,
  insert; the carrier always plays — keyed to a playing track renders non-silent, keyed to the same track silent is exact
  silence, and keyed to a silent track while another plays is exact silence). Ruling: the render proof lives in
  `vocoder_live.rs` beside the other stage-2 tests rather than in `tests/mixer.rs`, so the whole `DEVICE` contract is
  pinned in one file. The guide's vocoder page is Task 7's. Gates: `cargo test --workspace` passed, `cargo clippy
  --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed.

- **Task 5 — stage 3: the self modulator (2026-12-23).** The face's `SOURCE=SELF` state was already dark and inert (the
  `MOD` door lights only for a loaded `SAMPLE` or a keyed `DEVICE`, and `ui::open_vocoder_mod`'s `Own` arm opens nothing),
  so the face's behaviour needed no change; the one real gap was that Task 3's `VocoderSource` / `VocoderMix` /
  `VocoderShift` tips were dead catalogue entries — `draw_vocoder_row` passed the column's section tip to `knob_cell`, so
  the pointer landing on `SOURCE` showed `TRACK EFFECTS` and the `VocoderSource` text was never painted. `VocoderKnob` now
  carries `control()` (its own `tips::Control`, the way the row's keys already name `VocoderMod`), so each of the three
  knobs explains itself; the `VocoderSource` text now says the vocoder listens to its own sound (was "SELF is the
  carrier's own sound"), matching the `MOD` door's `SELF` detail line. No new state, no new atomic, no new learn target
  (`SOURCE` is still shared knob 0 and the core `Own` arm is untouched). Tests added to `tests/vocoder_live.rs`:
  `the_self_modulator_door_is_dark_and_listens_to_its_own_sound` (the `MOD` door's painted fills for `SELF` differ from its
  lit fills for a loaded `SAMPLE` and a keyed `DEVICE` — the dark face, not only the inert click Task 3 pinned — and both
  the `SOURCE` knob's tip and the door's tip say the vocoder listens to its own sound) and
  `a_self_source_vocoder_renders_and_shapes_its_carrier` (a full mixer render, `SOURCE=SELF`, `MIX=0` against `MIX=1`: the
  modulated output is non-silent — a silent `Own` arm at `MIX=1` would be exact zero, as `DEVICE` with no key is in Task 4
  — the carrier's fundamental survives, and the fourth harmonic's tilt relative to the fundamental drops to less than half
  the bypassed carrier's, so the vocoder shapes the carrier's spectrum rather than scaling it). Ruling: wiring all three
  knob tips (not just `SOURCE`) keeps `VocoderKnob::control` exhaustive against the catalogue and retires the three dead
  entries Task 3 added; cost if wrong is a different hover tooltip on `MIX`/`SHIFT`, never a behavioural one. The guide's
  vocoder page remains Task 7's. Gates: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D
  warnings` passed, `cargo fmt --check` passed.

- **Task 6 — the save file (2026-12-23).** `EffectSlot` gained `sample_name: ArcSwap<Option<Arc<str>>>` with
  `sample_name()`/`set_sample_name()` beside the `Arc<[f32]>` sample. `persist.rs`: `SavedSlot` gained `sample:
  Option<String>` (derives lost `Copy`; `Mix` and `GlobalMix` with it), `SAVE_VERSION = 43` with the migration line
  (a v42 document opens with no vocoder sample), and the vocoder store `data_dir().join("vocoder")`
  (`VOCODER_DIR`/`vocoder_samples_dir`/`vocoder_sample_path`, name validated by `document_name` so a path cannot escape)
  with `store_vocoder_sample(source, name, data_dir)` copying the decoded WAV verbatim beside a taken name (`free_name`,
  never overwriting) and `restore_vocoder_sample(slot, data_dir, rate)` decoding the named sample onto the slot, or for a
  missing/unreadable/invalid name clearing name and sample and returning the notice. `saved_slot` writes the slot's
  stored name; `apply_slot` sets the name and clears the decoded sample for the frame that knows the rate (the sampler's
  `want_patch` split). `main.rs`: the `SOURCE=SAMPLE` pick stores the decoded file in the vocoder store and records the
  stored name beside `set_sample`; `service_kits`'s rate-known block calls `restore_vocoder_sample` for every device
  slot and both global slots, so a loaded session's sample is restored (or its missing file noticed) once the stream is
  open. Tests in `tests/persist.rs`: version pin moved to 43 with the `"sample": null` / after-`switches` byte pins;
  `a_vocoder_sample_name_survives_save_and_load` (store lands beside a taken name, rejects a path-shaped name, slot name
  round-trips through `rack_to_saved`/`save`/`load_or_default`/`saved_to_shared`, and `restore_vocoder_sample` decodes
  it); `a_missing_vocoder_sample_loads_silent_with_a_notice` (a name with no file loads `None` with a notice naming it,
  and the dead name is forgotten); `a_version_42_document_opens_with_no_vocoder_sample`; every `SavedSlot` literal in
  `tests/persist.rs` and `tests/rack_recall.rs` gained `sample: None`, and `tests/clip_automation.rs` dropped its second
  hard-coded version literal for `SAVE_VERSION`. Ruling: loading a session restores the sample on the rate-known frame
  through a persist helper (like `fill_if_silent`), not inside `apply_slot`, because a `SavedState` has no sample rate;
  a rate change does not re-decode vocoder samples (Task 3's UI pick does not re-decode either), cost if wrong is a
  stale pitch after a stream reopen. Gates: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets --
  -D warnings` passed, `cargo fmt --check` passed.

- **Task 7 — the book, templates, and gates (2026-12-23).** Added `docs/guide/src/33-the-vocoder.md` (Part II, after
  `32-the-tx81z.md`) with a `SUMMARY.md` line and cross-references from `25-the-effects.md` and `24-the-mixer.md`: the
  `VOCODER` kind and its `INSERT`-only placement, the three knobs `SOURCE`/`MIX`/`SHIFT`, the `MOD` door (dark/inert for
  `SELF`, file dialog for `SAMPLE`, the shared `SIDECHAIN` card for `DEVICE`), the 16 log-spaced bands 80 Hz–8 kHz, the
  whole-file looped sample and its by-name save (version 43), the level-matched band envelopes, and `MIX` blending the dry
  carrier back in. `25-the-effects.md` gained the `VOCODER` row and `### VOCODER` section (the kind count moved twelve →
  thirteen there and in `24-the-mixer.md`, and the "only the compressor reads a key" claim was widened to the vocoder's
  `DEVICE`, which shares the same sidechain bytes; `check.sh` now guards both old claims). `docs/guide/src/img/vocoder-face.png`
  was captured on a fresh `Xvfb :210 -screen 0 2000x1400x24` (`getdisplaygeometry` `2000 1400`, window `1960x1340` at 2×
  software GL) with a fresh `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-vocoder`: `MIX` 1828,1126, `TRACK` slot 1 heading 130,840,
  the picker's `VOCODER` row 980,1186 (rects from a throwaway `examples/print_rects.rs`, deleted), pointer parked 1990,1390,
  `import -window` uncropped; the app and the Xvfb PID were killed and `pgrep` confirmed clear. `img/README.md` gained the
  phase-44 session note and a `vocoder-face.png` row. `check.sh` pins the page-33 vocoder facts (`VOCODER`, `SOURCE`, `MIX`,
  `SHIFT`, `MOD`, `SELF`, `SAMPLE`, `DEVICE`, `Choose a vocoder modulator`, `The whole sample loops`, `16 log-spaced bands`,
  `80 Hz to 8 kHz`) plus gone guards for `twelve kinds` and `Only the **compressor** reads a key`; its `the thirteen kinds one
  by one` pin follows the page. `midi/templates.rs` confirmed unchanged: the three knobs ride `EffectKnob { scope, index }
  (0/1/2)`, already mapped by the shipped templates through `focused_fx_knob(index)` and `KNOB 1..3` rows, so no new mapping
  is emitted. Gates: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` passed,
  `cargo fmt --check` passed, `./docs/guide/check.sh` passed (`guide: ok`).

- **Branch review (2026-12-23).** A read-only reviewer (fresh agent, `deepseek-v4-pro:high`) read the whole diff against this plan and
  AGENTS.md and answered the three review questions. Verdict: **OK with notes** — the branch does exactly what the plan claimed (one
  `EffectKind::Vocoder`, one `ModSource` catalogue, the shared `sidechain`/`key_pre` bytes, `SAVE_VERSION = 43`), breaks no convention
  (every `match` over `EffectKind`/`Engine`/`ModSource` written out, no `_` arm, no positional index map, no `==` on a catalogue enum, no
  hand-kept second list, no alloc/lock on the render path, `MIX=0` passes the input while `off` is exact silence, a missing sample is a
  `notice`), and leaves nothing untested without a recorded reason. Three report-only nits, settled by the executor: **(1)** the
  `EffectCtx.key` crate doc still said "empty for every kind but a keyed compressor" while the vocoder's `DEVICE` arm is a second reader —
  fixed (`effect.rs` now names both readers). **(2)** the vocoder sample store accumulates orphaned WAVs once no slot references them —
  not a plan breach (the brief never promised cleanup), recorded in `plans/future/wishlist.md` under "The vocoder". **(3)** when several
  slots reference missing samples, only the last one's notice is shown — left standing, because it matches the existing `fm`/`juno`/`tx81z`
  notice pattern and is a consistent, non-behavioural UX note rather than a bug.

## Revision (2026-12-23): `SOURCE` is a key, and a `RELEASE` knob takes its dial

The player revised the face after the first build: a `SOURCE` **dial** is wrong for a three-state choice, so it becomes a
**3-way cycling key** beside the `MOD` door, and the dial it frees becomes a new parameter. Approved 2026-12-23 ("Its a
3 way. Your calls are good").

- **`SOURCE` is now a key**, not a knob. It sits in the spare key slot (`rects.extras[0]`), next to `MOD` (`extras[1]`),
  shows the current source (`SELF`/`SAMPLE`/`DEVICE`, the existing `ModSource::label`, fit by the panel's text-fit), and a
  press cycles `SELF → SAMPLE → DEVICE → SELF`. It still **drives `knobs[0]`'s detent** (press advances
  `ModSource::from_index(source.index() + 1)` and writes the position), so the save file, the `EffectKnob` learn target
  and the shipped templates are untouched — only the rendering and the click change.
- **The freed dial is `RELEASE`** — the envelope follower's smoothing time. `MIX` and `SHIFT` keep their saved indices
  (1 and 2); `RELEASE` is saved at `knobs[3]`. The three dials read left-to-right `MIX`, `SHIFT`, `RELEASE`.
- **The release range**: `MIN_ENVELOPE_MS = 5.0` to `MAX_ENVELOPE_MS = 200.0`, log-spaced, replacing the fixed
  `ENVELOPE_MS = 20.0`. `set(on, source, mix, shift, release)` recomputes the one-pole `env_coeff` from
  `MIN * (MAX/MIN)^release`; `new` initialises it to `DEFAULT_ENVELOPE_MS = 20.0`. Launch `release = 0.4` (≈ 22 ms, the
  current sound). Left = tight/articulate, right = slow/legato.
- **No `SAVE_VERSION` bump.** `SavedSlot.knobs` is already `[f32; 6]` (`deserialize_six_knobs` pads older docs), so
  `knobs[3]` is a new *meaning* for an already-persisted slot, not a format change — and the vocoder has not shipped (the
  PR is open), so no older save reads `knobs[3]` as anything else.
- **Learn/template (call the player can veto).** `RELEASE` is learnable through the existing `EffectKnob { scope, index: 3 }`
  seam — no new `PerformanceTarget`. The shipped templates keep mapping `KNOB 1/2/3` = indices 0/1/2 (`SOURCE`/`MIX`/`SHIFT`),
  so `RELEASE` is learnable by hand but not in the default 3-knob template; no template change. `SOURCE` stays learnable as
  `EffectKnob { scope, index: 0 }`.

### Task R1 — the release parameter (core) and the catalogue

- `acid-core/src/effects/vocoder.rs`: replace `ENVELOPE_MS` with `MIN_ENVELOPE_MS`/`MAX_ENVELOPE_MS`/`DEFAULT_ENVELOPE_MS`;
  `set` gains `release: f32` and recomputes `env_coeff`; the `Effect` impl maps `p.knobs[3] → release`. Inline tests: a step
  in the modulator is tracked faster at `release = 0` than at `release = 1` (two runs, compare how many samples each `mod_env`
  band needs to reach a fraction of the step); the existing `set` callers gain the new argument; `BANDS`/`band_centres`/level
  tests unchanged.
- `acid-app/src/effects.rs`: the `Vocoder` entry's `knobs` caption list gains `"RELEASE"` at index 3
  (`["SOURCE", "MIX", "SHIFT", "RELEASE", "", ""]`), `launch[3] = 0.4`, and the `says` sentence names `RELEASE` (and that
  `SOURCE` is now a key). `ALL` length stays 13.
- No `persist.rs` change: confirm `SavedSlot.knobs: [f32; 6]` already holds index 3 and the existing `tests/persist.rs`
  vocoder round-trip still passes with `knobs[3]` set.

*Interfaces:* `Vocoder::set(on, source, mix, shift, release)`, `MIN_ENVELOPE_MS`/`MAX_ENVELOPE_MS`/`DEFAULT_ENVELOPE_MS`,
`EffectKind::Vocoder.knobs()[3] == "RELEASE"`, `launch[3] == 0.4`. Acceptance: `cargo test -p acid-core` green, the
catalogue tests green, and a fresh vocoder launches at `MIX 0.75`, `SHIFT 0.5`, `RELEASE 0.4` with `SOURCE=SELF`.

### Task R2 — the face: `SOURCE` key + three dials, tips, and the live tests

- `acid-app/src/ui/mixer_panel.rs`: `VocoderKnob::ALL` gains `Release` (4 variants; `index()` stays
  `ALL.iter().position(..)` so `Source=0`, `Mix=1`, `Shift=2`, `Release=3` — the saved indices, not a hand-kept map).
  `id()`/`control()` gain the `Release` arm. `draw_vocoder_row` draws `MIX`/`SHIFT`/`RELEASE` as the three dials in
  `rects.knobs[0..3]` (the non-`Source` variants, derived from `ALL`, not a second list), and draws the `SOURCE` key in
  `rects.extras[0]` (id `mix-vocoder-source`): `paint_key` showing the current source, lit/plain, a press cycles the source
  and writes `set_knob(0, position)`, a hover shows `VocoderSource`. `MOD` stays at `extras[1]` untouched.
- `acid-app/src/ui/tips.rs`: add `Control::VocoderRelease` (title `VOCODER RELEASE`, what: the envelope follower's release —
  left tracks the modulator tightly, right smooths it into a legato smear); reword `VocoderSource` so it reads as a key
  ("press to cycle SELF → SAMPLE → DEVICE"), not a knob.
- `acid-app/tests/vocoder_live.rs`: rewrite the `SOURCE`-stepping test as a key press (`SOURCE` key cycles `SELF → SAMPLE →
  DEVICE → SELF`, wraps); add a `RELEASE` knob test (writes `knob(3)` with the `RELEASE` caption); keep the `MOD` door,
  sidechain, and self-modulation tests green (they read `knob(0)`/the `MOD` door, which still work).

*Interfaces:* the three dials write `knob(1)`/`knob(2)`/`knob(3)`; the `SOURCE` key writes `knob(0)`. No change to
`ui::open_vocoder_mod` (the `MOD` door's routing is untouched) and no change to the sidechain bytes. Acceptance: live tests
green and the face shows three dials (`MIX`/`SHIFT`/`RELEASE`) plus the `SOURCE` key beside `MOD`.

### Task R3 — the book, the screenshot, and the gates

- `docs/guide/src/33-the-vocoder.md`: `SOURCE` is now a key (press to cycle), not a knob; the third knob is `RELEASE`
  (envelope smoothing, 5–200 ms log-spaced). Update the control list and any "three knobs" sentence.
- Re-capture `docs/guide/src/img/vocoder-face.png` on a fresh `TAKKA_ACID_DATA_DIR` at the 2× design size (verify the
  display is 2000 × 1400 and the window 1960 × 1340 before trusting the grab), and update its row in `img/README.md`.
- `docs/guide/check.sh`: add a pinned fact for `RELEASE` (and that `SOURCE` is a key) so the revised page's claims would
  fail the check if removed; keep the existing vocoder pins true.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` — all green. `pgrep -x takka-acid` empty (the human's own release instance is left alone — see
  the round note).

- **Task R1 — the release parameter and the catalogue (2026-12-23).** `acid-core/src/effects/vocoder.rs`: replaced the fixed
  `ENVELOPE_MS` with `pub const MIN_ENVELOPE_MS = 5.0`, `pub const MAX_ENVELOPE_MS = 200.0` and
  `pub const DEFAULT_ENVELOPE_MS = 20.0`; `new` still seeds `env_coeff` from `DEFAULT_ENVELOPE_MS`; `set` gains `release: f32`
  and recomputes `env_coeff = coefficient(MIN * (MAX/MIN)^release, sample_rate)`; `impl Effect` passes `p.knobs[3]`. Every
  existing inline `set` call gained the new argument (`0.4`), and one new inline test
  `release_smooths_the_envelope_follower` runs two fresh vocoders over a modulator amplitude step at band 8 for 480 samples
  and asserts `release = 0.0` tracks it more than twice as far as `release = 1.0`, plus the `env_coeff` endpoints and mid
  point against the log-spaced formula. `acid-app/src/effects.rs`: the `Vocoder` catalogue entry's `knobs` is now
  `["SOURCE", "MIX", "SHIFT", "RELEASE", "", ""]`, `launch[3] = 0.4`, and `says` names the `SOURCE` key and `RELEASE` in
  one sentence; `ALL` stays 13. The catalogue pin test moved `knob_count` 3 → 4 and `pages` 1 → 2 (both derived from the
  captions; the vocoder draws its own row, so the page key is never drawn for it). No `persist.rs` change: `SavedSlot.knobs` is
  already `[f32; 6]` and `tests/persist.rs` passed unchanged with `knobs[3] = 0.4`. Gates: `cargo test --workspace` passed,
  `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed.

- **Task R2 — the face: `SOURCE` key + three dials (2026-12-23).** `mixer_panel.rs`: `VocoderKnob::ALL` gained `Release`
  (now `[Source, Mix, Shift, Release]`), `index()` unchanged as `ALL.iter().position(..)`, `id()`/`control()` gained the
  `Release` arm (`mix-vocoder-release`, `tips::Control::VocoderRelease`), and `is_dial()` separates the three dials from
  the `Source` key so `draw_vocoder_row` zips the non-`Source` variants (derived from `ALL`) onto `rects.knobs[0..3]`
  with their `captions[index]` and `effect_knob_target(scope, index)` — no second positional list. `SOURCE` is drawn as a
  lit cycling key in `rects.extras[0]` (id `mix-vocoder-source`), showing `ModSource::from_position(effect.knob(0)).label()`,
  cycling on click to `ModSource::from_index((source.index() + 1) % ModSource::ALL.len() as u8)` and writing
  `set_knob(0, next.index() as f32 / (ModSource::ALL.len() - 1) as f32)` plus `state.dirty`; hover is
  `tips::Control::VocoderSource` with learn target `effect_knob_target(scope, 0)`. `MOD` stayed at `extras[1]` with its
  `open_vocoder_mod` routing untouched. `VocoderCell::snap`/`value_text` gained `Release` (plain 0…1, percentage like
  `MIX`/`SHIFT`; the `Source` arms stay written out for exhaustiveness). Ruling: `ModSource::from_index` clamps rather than
  wraps, so the key applies the modulo before calling it; the key is painted `lit = true` because it always names a live
  source (not an on/off state). Also fixed the learn-session pick overlay in `draw_band`: it generically treated cell `i` as
  `EffectKnob { base + i }` and `extras[0]` as `EffectSwitch 0`, which for the vocoder now drew `MIX`/`SHIFT`/`RELEASE` as
  knobs 0/1/2 and its `SOURCE` key as a switch; the overlay now maps the vocoder's cells to its dials' `VocoderKnob::index()`
  and `extras[0]` to `EffectKnob 0`, so learn picks match the controls' hover targets. Cost if wrong: a learn-session click
  on a vocoder control teaches a different target (only the vocoder kind's mapping changed). `tips.rs`: added
  `VocoderRelease` (`VOCODER RELEASE`, envelope follower release — tight/articulate left, legato smear right) and reworded
  `VocoderSource` as "Press to cycle … through SELF, SAMPLE and DEVICE". `tests/vocoder_live.rs`: rewrote the `SOURCE`
  stepping test as `the_source_key_cycles_through_its_sources_and_wraps` (clicking `extras[0]` cycles `SELF → SAMPLE →
  DEVICE → SELF` and asserts `knob(0)`'s detents), added `the_release_knob_writes_the_fourth_slot_knob` (paints `RELEASE`
  on both rows, dragging `knobs[2]` writes only `knob(3)`), updated the row captions/drag test to `MIX`/`SHIFT`/`RELEASE`
  dials at `knobs[0..3]` and `SELF` on the key, and pointed the self-modulator `SOURCE` hover at `extras[0]`. The `MOD`
  door, sidechain, sample and self-modulation tests stayed green unchanged. Gates: `cargo test --workspace` passed (154 test
  binaries ok), `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed. The guide and
  screenshot remain Task R3's.

- **Task R3 — the book, the screenshot, and the gates (2026-12-24).** `docs/guide/src/33-the-vocoder.md`: the face table now
  reads `SOURCE` as a cycling **key** (press `SELF → SAMPLE → DEVICE → SELF`, printing the current source) and lists the three
  dials `MIX` `SHIFT` `RELEASE`; the `RELEASE` row gives the envelope follower's log-spaced ~5–200 ms smoothing (left tight,
  right legato), the "Sixteen bands" section says what `RELEASE` sets on the follower, and "Learning and saving" says all four
  are learnable through `KNOB 1..4` with the shipped templates mapping only the first three (`RELEASE` teachable by hand). The
  intro alt text, the launch sentence (`SOURCE` = `SELF`, `MIX` 75%, `SHIFT` centred, `RELEASE` ≈ 22 ms) and the `MOD`
  behaviour were kept. `docs/guide/src/img/vocoder-face.png` was retaken on a fresh `Xvfb :220 -screen 0 2000x1400x24`
  (`getdisplaygeometry` `2000 1400`, `getwindowgeometry` `1960x1340`) and fresh empty `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-vocoder-r3`
  with the same `MIX` → `TRACK` heading → picker `VOCODER` drive as the first picture; because a kind pick keeps the slot's
  previous `REVERB` positions (`knobs = [0.5, 0.5, 0, 0]`), the `SOURCE` key at 83,864 was clicked twice (`SAMPLE → DEVICE →
  SELF`) so the picture shows the launch `SELF` with `MOD` dark; both the revision paragraph and the `img/README.md` row record
  this. `docs/guide/check.sh`: the page-33 pin loop gained `RELEASE` and a revision loop pins the `SOURCE` key wording, the
  cycling phrase and the 5–200 ms log-spacing, while `gone` guards keep "`SOURCE` is a **detent**" and "Three knobs, one door"
  out. Gates (all green): `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` passed,
  `cargo fmt --check` passed, `./docs/guide/check.sh` printed `guide: ok`. The debug app and `Xvfb :220` started for the grab
  were killed; only the human's own `target/release/takka-acid` remains.

- **Revision review (2026-12-24).** A read-only reviewer (fresh agent, `deepseek-v4-pro:high`) read the revision diff (`c5aa5ad..HEAD`) against
  the "## Revision" section and AGENTS.md. Verdict: **OK with one report-only nit.** Q1 (does it do what the revision said, and only that):
  yes — `SOURCE` is a cycling key writing `knob(0)`, the three dials are `MIX`/`SHIFT`/`RELEASE` derived from `ALL` (no second list),
  `RELEASE` is the log-spaced envelope smoothing; no new `PerformanceTarget`, no template change, no `SAVE_VERSION` bump (correct — `knobs[3]`
  was already persisted and the vocoder is unshipped). Q2 (conventions): no break — `VocoderKnob::index()` is `ALL.iter().position(..)`, the
  dials are `filter(|k| k.is_dial())` (a full match, no `_`), `SOURCE`/`RELEASE` learn targets are the right indices, `knob_count()==4`/
  `pages()==2` is documented as harmless (the custom row never draws `page_key`), `set`/`process` allocate and lock nothing. Q3 (untested):
  nothing unrecorded — the `SOURCE` wrap is a live test, `RELEASE`'s DSP effect is a core test and its UI wiring a live test. The one nit — a
  stale `mixer.rs` comment naming three vocoder controls instead of four — was fixed by the executor (`SOURCE`, `MIX`, `SHIFT`, `RELEASE`).

## Round 2 — the fixes, the 2-way `SOURCE`, and the compressor makeup

The player, testing the merged branch, found four things. Decided 2026-12-24.

1. **The vocoder kills the sound when a mod source is picked** — the `Device` arm returns `0.0` when the key is empty
   (`sidechain == 0`, the vocoder's own device, or a dead number), unlike the compressor which falls back to its own input.
   Fix: `Device` reads `input[i]` when the key is empty/short, so `DEVICE` with no key = `SELF` = self-modulation.
2. **A muted source stops modulating** — both key taps are taken *after* the mute (`post_out = pre*level*fade`,
   `pre_out = pre*fade` in `render_slot`), so a muted track feeds silence to the key. Fix: take both key taps **before** the
   mute — `post_out = pre * level` (post-fader), `pre_out = pre` (pre-fader). The **sends** and the dry tap are untouched;
   only the sidechain key changes. This applies to the compressor's key too (it reads the same taps), so a modulation source
   no longer needs to be heard. `key_pre` now means `false` = after the fader, `true` = before it, and neither sees the mute.
3. **`SOURCE` becomes 2-way.** Remove `SELF` from the toggle: the `SOURCE` key cycles `DEVICE ↔ SAMPLE`. `SELF` is chosen
   from the device list (the sidechain card's `SELF` row) — `DEVICE` with `sidechain == 0` *is* `SELF`. So `ModSource` drops
   its `Own` variant: `ALL = [Device, Sample]`, `Device` reads the key (empty → own input, per fix 1), `Sample` the looped
   sample. A fresh vocoder launches at `DEVICE` with `sidechain == 0` — self-modulation, exactly the old `SELF` launch.
4. **The compressor gains a `MAKEUP` knob on a page 2** (like the amp's). `MAKEUP` is a linear gain, `0.0` = unity (no
   change) → `1.0` = +24 dB, default `0.0`, at `knobs[3]` (already persisted, so **no `SAVE_VERSION` bump**). Page 1 stays
   `THRESH`/`RATIO`/`RELEASE` + `FAST`/`SC`; page 2 shows `MAKEUP`. The compressor's `set` gains `makeup` and `process`
   multiplies its output by the makeup gain (the wishlist already sketched this).

### Task F1 — the core: `ModSource` 2-way, the `Device` fallback, and the pre-mute key tap

- `acid-core/src/effects/vocoder.rs`: `ModSource` becomes `[Device, Sample]` (drop `Own`; `ALL`, `index`/`from_index`/`label`
  derive from it). `from_position` snaps over 2 detents. `process`'s `Device` arm reads `input[i]` when the key is empty or
  short (`key.len() < n`), `key[i]` otherwise. The `Effect` impl is unchanged (still `knobs[0] → from_position`). Tests: the
  `Own` arm's tests are re-pointed — `Device` with an empty key follows `input` (self), `Device` with a key follows the key;
  the 2-detent `from_position` maps both ends; `Sample` loops as before.
- `acid-app/src/effects.rs`: the vocoder's `launch[0]` becomes `ModSource::Device.index() as f32 / (ModSource::ALL.len() - 1) as f32`
  (= `0.0`), and the `says` sentence says `SOURCE` is `DEVICE`/`SAMPLE` (pick `SELF` from the device list). `knobs` caption
  list stays `["SOURCE", "MIX", "SHIFT", "RELEASE", "", ""]`.
- `acid-app/src/audio/mixer.rs`: in `render_slot`, the two key taps become pre-mute — `post_out[i] = pre * level;` and
  `pre_out[i] = pre;` (drop the `* fade` from each). Update the doc comments on `Taps`, `key_for`, `render_slot`'s tap block,
  and `state::EffectSlot::key_pre` to say the key is taken **before** the mute. Tests: the mixer/sidechain tests that pinned
  "muted source = silent key" are updated to assert the key now carries the muted source's signal.

*Interfaces:* `ModSource { Device, Sample }`, `Device` empty-key → own input, key taps pre-mute. Acceptance: `cargo test
-p acid-core` green; the vocoder `DEVICE`+empty-key render is non-silent and follows the carrier; a muted source still keys.

### Task F2 — the face: a 2-way `SOURCE` key and the `MOD` door

- `acid-app/src/ui/mixer_panel.rs`: the `SOURCE` key now cycles `Device ↔ Sample` (two detents — `from_index((index + 1) % 2)`),
  showing the current source's label (`DEVICE`/`SAMPLE`). The `MOD` door's arms: `Device` → opens the sidechain card (its
  detail, when `sidechain == 0`, says `SELF` — the vocoder listening to its own sound, mirroring the compressor's `SC`),
  `Sample` → opens the file picker (lit when a sample is loaded). Drop the `Own` arm. The three dials `MIX`/`SHIFT`/`RELEASE`
  and the `MOD`/`ON` keys are unchanged.
- `acid-app/src/ui/tips.rs`: reword `VocoderSource` to "press to cycle `DEVICE`/`SAMPLE`; pick `SELF` from the sidechain card".
- `acid-app/tests/vocoder_live.rs`: the `SOURCE`-key test cycles `DEVICE ↔ SAMPLE` and wraps; the `MOD`-door test asserts
  `DEVICE` opens the sidechain card (with `SELF` when unkeyed) and `SAMPLE` opens the file picker; a render test pins that
  `DEVICE` with no key (sidechain `0`) follows the carrier (self-modulation) — the fix-1 live proof.

### Task F3 — the compressor makeup (page 2)

- `acid-core/src/effects/compressor.rs`: `set` gains `makeup: f32`; `process` multiplies its output by a linear gain
  `MIN_MAKEUP_DB = 0.0` → `MAX_MAKEUP_DB = 24.0` (`10^(db/20)`), so `out = input * gain * makeup_gain`. `gain()` keeps
  returning the compression gain alone. The `Effect` impl maps `knobs[3] → makeup`. Tests: makeup at `1.0` raises a
  compressed signal by ≈ +24 dB vs `0.0` (unity); `0.0` leaves a constant input unchanged.
- `acid-app/src/effects.rs`: the compressor's `knobs` become `["THRESH", "RATIO", "RELEASE", "MAKEUP", "", ""]`, `launch[3]
  = 0.0`, `says` mentions `MAKEUP`. `knob_count` 3 → 4, `pages` 1 → 2.
- `acid-app/src/ui/mixer_panel.rs`: the compressor's row gains a page 2 — page 1 the three knobs + `FAST` + `SC`, page 2 the
  `MAKEUP` dial; a `1/2` page key (the amp's `page_key` pattern) flips them. Follow how the amp's two pages and the generic
  `draw_plain_row` page mechanism work; keep the `FAST`/`SC`/`ON` keys and their ids stable across pages.
- `acid-app/src/ui/tips.rs`: `MAKEUP` tip (or reuse a generic one) — the compressor's output gain after the curve.
- Tests: a live test that the compressor shows `MAKEUP` on page 2 and writes `knob(3)`; the existing compressor tests keep
  `knobs[3]` defaulting to `0.0`.

### Task F4 — the book, the screenshot(s), and the gates

- `docs/guide/src/33-the-vocoder.md`: `SOURCE` is now 2-way (`DEVICE`/`SAMPLE`); `SELF` is picked from the device list; a
  muted/faded source still modulates (the key is pre-mute). Update the page's face table and the "Learning and saving" line.
- `docs/guide/src/25-the-effects.md` (or the compressor's page): the compressor has a page-2 `MAKEUP` gain.
- Re-capture the affected screenshot(s) on a fresh `TAKKA_ACID_DATA_DIR` at 2× (verify display 2000×1400 / window 1960×1340),
  update `img/README.md`, and update `docs/guide/check.sh` pins (`DEVICE`/`SAMPLE` 2-way, `SELF` from the device list, the
  compressor `MAKEUP`, the pre-mute key).
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` — all green. `pgrep -x takka-acid` prints nothing this round started (the human's release instance
  is left alone).

- **Task F1 — the core: 2-way `ModSource`, the `Device` fallback and the pre-mute key tap (2026-12-24).**
  `acid-core/src/effects/vocoder.rs`: `ModSource` is now `[Device, Sample]` (`#[default]` `Device`, `ALL: [ModSource; 2]`, `label`
  `DEVICE`/`SAMPLE`, `index`/`from_index` as before, `from_position` snapping over two detents); `process`'s `Device` arm reads
  `key[i]` when `key.len() >= n` and falls back to `input[i]` otherwise, so an empty or short key is self-modulation (the old
  `SELF`/`Own`), while `Sample` is unchanged (looped, `None`/empty silent); the module, `set` and `process` docs updated; inline
  tests re-pointed (`device_without_a_key_follows_input`, empty/short fallback in `device_follows_key_and_not_input`, the 2-detent
  `mod_source_detents_and_index_round_trip`, `Device` in the level/shift/release tests). `acid-app/src/effects.rs`: `Vocoder`
  `launch[0]` is `ModSource::Device.index() as f32 / (ModSource::ALL.len() - 1) as f32` (= `0.0`) and `says` names
  `DEVICE`/`SAMPLE` with `SELF` picked from the device list; the catalogue test repointed to `Device`. `acid-app/src/audio/mixer.rs`:
  `render_slot`'s key taps are pre-mute (`post_out[i] = pre * level`, `pre_out[i] = pre`; `dry`, the send `tapped`, the meter and
  the pan are unchanged), docs on `Taps`, `key_for`, the `key_out` parameter, `keys`/`keys_pre` and the tap block updated;
  `state.rs`'s `EffectSlot::key_pre` and `persist.rs`'s `SavedSlot::key_pre` docs now say neither tap sees the mute. Tests:
  `tests/mixer.rs` `the_key_carries_its_source_before_the_mute` and `the_key_carries_a_muted_source_at_both_taps` replace the two
  "muted source = no key" pins and assert a muted source still ducks; `tests/vocoder_live.rs` had to drop the removed `Own`
  references to compile — `SOURCE` runs `DEVICE ↔ SAMPLE`, unkeyed `Device` is the self-modulator (render/spectral proof
  repointed), the `MOD`-door test is now `the_mod_door_opens_the_file_picker_for_sample` (the old "inert for SELF" arm is gone),
  and the row caption expects `DEVICE` on launch. Face changes beyond removing the `Own` arms (`mixer_panel.rs`/`ui/mod.rs`; tips
  still carry the old wording) are left for Task F2. Ruling: dropping `Own` makes the face and its live tests fail to compile or
  pass without removing those arms and repointing `SELF` to `Device` with no key, so the minimal compile/repoint edits were made
  here while F2 owns the new 2-way door wording and the sidechain-card `SELF` detail; cost if wrong is a few overlapping lines in
  F2's files. Gates: `cargo test --workspace` passed (154 test binaries ok), `cargo clippy --workspace --all-targets -- -D
  warnings` passed, `cargo fmt --check` passed.

- **Task F2 — the face: a 2-way `SOURCE` key and the `MOD` door (2026-12-24).** `mixer_panel.rs`: `draw_vocoder_row`'s
  `SOURCE` key already wraps `ModSource::from_index((source.index() + 1) % ALL.len())` over the 2-variant catalogue, so a press
  cycles `DEVICE ↔ SAMPLE` (confirmed; `knobs[0]` detents `0.0`/`1.0`); the `MOD` door's `match source` has only `Device`
  and `Sample` arms (the `Own` arm is gone everywhere, including `ui::open_vocoder_mod`'s written-out 2-arm match). For an
  unkeyed `Device` (`sidechain == 0`) the `MOD` door's detail now says `SELF: the vocoder listens to its own sound. Click to
  choose a track.` (mirroring the compressor's `SC` `SELF` wording) and the door stays dark until keyed; a keyed `Device` names
  the track, and `Sample` is unchanged. `tips.rs`: `VocoderSource` now reads "Press to cycle DEVICE/SAMPLE: SAMPLE loops a WAV
  you loaded, and DEVICE listens to its key; pick SELF from the device list for the vocoder to listen to its own sound.", and
  `VocoderMod` no longer says `SELF` has nothing to pick (DEVICE opens the sidechain card where SELF is chosen). `MIX`/`SHIFT`/
  `RELEASE` tips unchanged. Tests in `tests/vocoder_live.rs`: `the_source_key_cycles_through_its_sources_and_wraps` (already
  repointed by F1) pins `DEVICE ↔ SAMPLE` and the `knob(0)` detents; `the_mod_door_tip_names_what_it_opens_and_what_is_loaded`
  now also asserts the unkeyed `DEVICE` door says `SELF` and "its own sound"; `the_mod_door_opens_the_sidechain_card_for_device`
  asserts the `SELF` detail before the card opens; the sample-picker and sidechain-card tests stay green; the fix-1 live proof
  `a_self_source_vocoder_renders_and_shapes_its_carrier` explicitly pins `sidechain(0)` on a `DEVICE`-source carrier render
  (non-silent and spectrally shaped). Gates: `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D
  warnings` passed, `cargo fmt --check` passed. The guide wording and screenshot are Task F4's.

- **Task F3 — the compressor makeup on page 2 (2026-12-24).** `acid-core/src/effects/compressor.rs`: added
  `MIN_MAKEUP_DB = 0.0` / `MAX_MAKEUP_DB = 24.0`; `Compressor` gained `makeup_gain: f32` (default `1.0` at `new`); `set` now takes
  `makeup: f32` and stores `db_to_linear(MIN + (MAX - MIN) * makeup.clamp(0,1))`; `process` multiplies each sample by
  `gain * makeup_gain`, while `gain()` still returns the compression gain alone; the `Effect` impl maps `p.knobs[3] → makeup`
  (knobs: THRESH, RATIO, RELEASE, MAKEUP). The module doc's "No makeup gain" note now describes the page-2 gain. Tests in
  `acid-core/tests/compressor.rs`: the helper passes `makeup = 0.0`; `makeup_at_the_right_is_twenty_four_decibels_above_unity`
  compares the settled peak at `1.0` against unity (ratio matches `10^(24/20)` within 1 %, compression gain identical), and
  `makeup_at_the_left_leaves_a_constant_input_unchanged` pins unity. `acid-app/src/effects.rs`: compressor `knobs` is
  `["THRESH", "RATIO", "RELEASE", "MAKEUP", "", ""]`, `launch` unchanged (`launch[3] = 0.0`), `says` names `MAKEUP` on page 2,
  `knob_count() == 4` / `pages() == 2` pinned in the catalogue test. `acid-app/src/ui/boxed.rs` + `mixer_panel.rs`: the spare-key
  row now splits three ways (`extras: [Rect; 3]`) so the compressor can keep `FAST` at `extras[0]` and `SC` at `extras[1]` and
  put the `1/2` page key at the new rightmost `extras[2]`; `draw_compressor_row` takes the `EffectPageKey`, draws page 1's three
  knobs (0–2) and page 2's single `MAKEUP` dial (knob 3, blank cells skipped) plus the `page_key`, and leaves `FAST`/`SC`/`ON`
  rects and ids untouched across pages; the learn-pick overlay skips blank knob cells so page 2 cannot teach knobs 4/5. The
  delay/vocoder rows leave `extras[2]` unpainted, and the shared spare-key geometry test now checks all three keys share the row.
  `tips.rs`: new `Control::CompMakeup` (`COMP MAKEUP`, the output gain after the curve, unity left to +24 dB right) used on the
  page-2 dial. Test `tests/mixer_live.rs::the_compressor_shows_makeup_on_page_2_and_writes_the_fourth_knob` clicks `extras[2]`,
  asserts `MAKEUP` shows and page 1's captions hide, `FAST`/`SC`/`ON` stay, and dragging the page-2 cell writes `knob(3)` alone;
  `the_compressor_row_draws_its_knobs_and_its_keys` also expects the `1/2` key on both rows. Ruling (supervisor, Option A): the
  row's spare-key row went from two rects to three so the page key fits beside `FAST` and `SC` without moving either; cost if
  wrong is narrower spare keys on the delay/vocoder/compressor rows (font-fit already shrinks labels). Gates: `cargo test
  --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed. The guide and
  screenshots are Task F4's.

- **Task F4 — the book, the screenshots, and the gates (2026-12-24).** `docs/guide/src/33-the-vocoder.md`: `SOURCE` is now a
  2-way key cycling `DEVICE ↔ SAMPLE` (printing the current source), with `SELF` picked from the sidechain card's device list
  and an unkeyed `DEVICE` listening to the carrier's own sound; "The modulators" folds `SELF` into the `DEVICE` section, the
  `MOD` door description follows (DEVICE opens the card with `SELF` first, dark until a source has something behind it), and
  the pre-mute key is documented (both taps before the source track's mute, `POST` after the fader / `PRE` before it, so a
  muted source still modulates and a faded-down source still modulates on `PRE`). The launch line is `SOURCE` = `DEVICE` with
  no track picked, the bands section reads the key-for-DEVICE/own-input-for-SELF split, and "Learning and saving" says the
  `SOURCE` key drives knob 0 (`KNOB 1..4`). `docs/guide/src/25-the-effects.md`: compressor gains `MAKEUP` on page 2 in the
  knob table and a paragraph on the `1/2` page view, the "no makeup knob" claim is gone, the `PUMP` comparison is reworded,
  and two new pictures (`compressor-face.png` page 1 with the `1/2` key, `compressor-face-page2.png` with `MAKEUP` alone)
  sit by the compressor section; the table rows for `COMPRESSOR` (`THRESH`/`RATIO`/`RELEASE` · `MAKEUP`; `FAST`/`SLOW`,
  `SC`, `1/2`) and `VOCODER` (`MIX`/`SHIFT`/`RELEASE`; `SOURCE`, `MOD`) follow, the sidechain tap table now says "before its
  mute" at both taps with the old "mute takes the key away either way" sentence replaced, and the `VOCODER` section is
  rewritten for the 2-way source. `24-the-mixer.md` and `20-reference.md`: the two-page kinds and the one-exception wording
  include the compressor, the picker's `ten audio kinds` include `VOCODER`, the band caption list mentions the compressor's
  `1/2` key, the sidechain note says both taps are before the source's mute, and `PUMP`/`VOCODER` are named as having no
  routing toggle. `docs/guide/check.sh`: the page-33 loop pins the 2-way cycle (`DEVICE ↔ SAMPLE`), unkeyed `DEVICE` = `SELF`,
  the `SOURCE` launch, the pre-mute statement and the muted-source wording; a new page-25 loop pins `MAKEUP`'s page-2 table
  row and paragraph, the pre-mute key and `before its mute`; the old `no makeup knob` pin is removed and `gone` guards added
  for `no makeup knob`, `lack of a makeup knob`, `after its mute`, `SELF → SAMPLE → DEVICE`, `SELF/SAMPLE/DEVICE`, `3-way`,
  `three modulators` and `dark and inert`. Screenshots retaken on a fresh `Xvfb :230 -screen 0 2000x1400x24`
  (`DISPLAY=:230 xdotool getdisplaygeometry` said `2000 1400`, `getwindowgeometry` then `1960x1340`, 2× software GL) with
  fresh empty data directories `/tmp/takka-guide-vocoder-f4`, `/tmp/takka-guide-comp-f4` and `/tmp/takka-guide-sc-f4`:
  `vocoder-face.png` (SOURCE reading `DEVICE`, `MOD` dark), `compressor-face.png` and `compressor-face-page2.png` (new),
  `sidechain-card.png` (compressor row with its `1/2` key) and `effect-picker.png` (13 kinds including `VOCODER` — stale
  since the vocoder landed); `img/README.md` gained the round-2 session note, two new rows and updated recipes. The debug app
  and `Xvfb :230` were killed (`pgrep -a takka-acid` shows only the human's `target/release/takka-acid`; `pgrep -a Xvfb` is
  empty), and the throwaway `examples/print_rects.rs` was deleted. Gates: `cargo test --workspace` passed, `cargo clippy
  --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed, `./docs/guide/check.sh` printed `guide: ok`.

- **Round 2 review (2026-12-24).** A read-only reviewer (`deepseek-v4-pro:high`) read the round-2 branch tip against "## Round 2"
  and AGENTS.md (no `git` in its environment, so it read `HEAD`). Verdict: **OK with notes** — Q1 (does it do what round 2 said,
  and only that): yes — `ModSource { Device, Sample }` with the empty/short-key → carrier fallback, the pre-mute key taps (dry and
  send taps still carry the mute), the 2-way `SOURCE` key, the compressor `MAKEUP` at `knobs[3]`, no `SAVE_VERSION` bump, no new
  learn target, no renamed `egui::Id`. Q2 (conventions): no break — no `_` arms, `ModSource::index` is `ALL.iter().position(..)`,
  the shared `[Rect; 3]` spare-key layout leaves the third slot unpainted for delay/vocoder, `MAKEUP` defaults to unity, no
  alloc/lock on the audio path, guide/`check.sh` agree with the panel. Q3 (untested): nothing unrecorded — muted-source keying is
  pinned at the tap seam (`the_key_carries_its_source_before_the_mute`, `the_key_carries_a_muted_source_at_both_taps`), the
  `DEVICE`+unkeyed self-modulation proof, and the makeup DSP/UI tests all exist. One report-only nit — `25-the-effects.md`'s
  intro still said "nothing is hidden except an `AMP`'s second page" while the same page names two two-page kinds — fixed by the
  executor ("a two-page kind's second page").

- **Bug fix (2026-12-24): the vocoder's sample loader was WAV-only.** The file picker offered all five containers (`Container::
  dialog_filter`), but `persist::load_vocoder_sample` decoded with `wav::decode` — so an MP3 (or FLAC/OGG/M4A) failed to decode,
  the `notice` cleared, the slot kept `sample = None`, and `SOURCE=SAMPLE` at `MIX=1` was exact silence. The player hit this with
  a `.mp3` loop. Fixed by routing `load_vocoder_sample` through `decoder::decode_any` (the sampler's import door, sniff-based, all
  five containers, cutting at `MAX_SAMPLES` rather than refusing) and returning `decoder::DecodeError`; the store still copies the
  source bytes verbatim and the load re-sniffs them, so a stored MP3 round-trips. `main.rs`'s dialog doc and the stale "not a WAV"
  test message were updated, and `a_vocoder_sample_loads_an_mp3` pins an MP3 fixture. Gates green; committed.

## Round 3 — the vocoder's second page (`RES` + `ATTACK`)

The player confirmed the vocoder works and asked for a second page to make it more usable, with a `1/2` selector beside `MOD`
(the third spare key is already there from the compressor). Decided 2026-12-24; the two page-2 knobs are the builder's call
(`RES` and `ATTACK`).

- **`RES`** — the band-pass sharpness. `MIN_Q = 2.0` → `MAX_Q = 12.0`, log-spaced, `DEFAULT_Q = 4.0` (today's `BAND_Q`).
  Sharper bands shape a lone note instead of letting it leak through every band; the top of the travel rings. The biquad banks
  re-tune (keeping their history, so a turn bends rather than clicks) when `q` moves, exactly as the analysis bank already
  re-tunes for `SHIFT`.
- **`ATTACK`** — the envelope follower's attack, the missing half of `RELEASE`. `MIN_ATTACK_MS = 5.0` → `MAX_ATTACK_MS =
  200.0`, log-spaced, `DEFAULT_ATTACK_MS = 20.0`. The follower becomes a two-coefficient one-pole (rise with the attack, fall
  with the release), the compressor's peak-follower shape.
- **Knobs:** `knobs[4] = "RES"`, `knobs[5] = "ATTACK"` (the catalogue's six positions are now full). `launch[4] = 0.4`
  (≈ Q 4) and `launch[5] = 0.4` (≈ 22 ms). The face's three dials become five across two pages — page 1 `MIX`/`SHIFT`/`RELEASE`,
  page 2 `RES`/`ATTACK` — with the `SOURCE` key still at `extras[0]`, `MOD` at `extras[1]`, and the `1/2` page key at
  `extras[2]` (the compressor's `page_key` pattern).
- **No `SAVE_VERSION` bump** — `knobs` is already `[f32; 6]`, and `knobs[4]`/`knobs[5]` are new meanings for already-persisted
  cells, not a format change.

### Task P1 — the core: variable `Q` and `ATTACK` (acid-core)

- `acid-core/src/effects/vocoder.rs`: replace `BAND_Q` with `MIN_Q`/`MAX_Q`/`DEFAULT_Q`; `set` gains `q: f32` and `attack: f32`
  (`set(on, source, mix, shift, release, q, attack)`), recomputing the biquad `Q` (log-spaced `MIN_Q * (MAX_Q/MIN_Q)^q_pos`) and
  re-tuning both banks when it changes, and recomputing two one-pole coefficients — `attack_coeff` and `release_coeff` — from
  `MIN_ATTACK_MS`/`MAX_ATTACK_MS` and the existing release range. `process`'s envelope update becomes `env += coeff * (filtered.abs()
  - env)` where `coeff` is the attack or release coefficient by whether the input rises or falls. The `Effect` impl maps
  `knobs[4] → q`, `knobs[5] → attack`. Tests: `Q` sharper (a higher `q`) narrows a single band's response; `attack` faster rises
  to a step sooner; defaults reproduce today's `Q=4` and 20 ms.
- No `persist.rs`/`effects.rs` change here; the catalogue and face are P2's.

### Task P2 — the catalogue, the second page, and the live tests (acid-app)

- `acid-app/src/effects.rs`: the vocoder's `knobs` becomes `["SOURCE", "MIX", "SHIFT", "RELEASE", "RES", "ATTACK"]`, `launch[4] =
  0.4`, `launch[5] = 0.4`, and `says` names `RES`/`ATTACK`. `knob_count` 4 → 6, `pages` 2.
- `acid-app/src/ui/mixer_panel.rs`: `VocoderKnob::ALL` gains `Res` and `Attack` (six variants; `index()` stays `position()`);
  `id()`/`control()` gain the arms. `draw_vocoder_row` now takes `page` and an `EffectPageKey` (the compressor's F3 shape) and
  draws the current page's three dials (page 1 `MIX`/`SHIFT`/`RELEASE`, page 2 `RES`/`ATTACK` plus one blank cell); the `1/2`
  page key goes at `rects.extras[2]`. `SOURCE` (`extras[0]`) and `MOD` (`extras[1]`) are unchanged. The learn overlay keeps
  mapping the dial indices correctly (the round-2 `draw_band` fix).
- `acid-app/src/ui/tips.rs`: `Control::VocoderRes` and `Control::VocoderAttack`.
- `acid-app/tests/vocoder_live.rs`: the `1/2` key flips to page 2 and `RES`/`ATTACK` write `knob(4)`/`knob(5)` with their
  captions; the existing render tests stay green (defaults reproduce the old sound).

### Task P3 — the book and the gates

- `docs/guide/src/33-the-vocoder.md`: add `RES` (band sharpness) and `ATTACK` (envelope attack) to the face table and the
  two-page note; retake `vocoder-face.png` on a fresh `TAKKA_ACID_DATA_DIR` at 2× (verify display 2000×1400 / window 1960×1340),
  update `img/README.md`, and add `RES`/`ATTACK` pins to `docs/guide/check.sh`.
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh` — all green. No `takka-acid`/`Xvfb` left running (the human's release instance stays up).

- **Task P1 — the core: variable `Q` and `ATTACK` (2026-12-24).** `vocoder.rs`: `BAND_Q` is replaced by `MIN_Q = 2.0`,
  `MAX_Q = 12.0`, `DEFAULT_Q = 4.0`; added `MIN_ATTACK_MS = 5.0`, `MAX_ATTACK_MS = 200.0`, `DEFAULT_ATTACK_MS = 20.0`. `Vocoder` gains
  a `q` field and `attack_coeff`/`release_coeff` replace the single `env_coeff`; `new` lays out `DEFAULT_Q` and the 20 ms/20 ms
  follower. `set(on, source, mix, shift, release, q, attack)` maps `q` log-spaced `MIN_Q * (MAX_Q/MIN_Q)^q_pos` and, when it
  differs, re-tunes both banks (`retune_analysis` recomputes the level-matching norms for the new `Q`; new `retune_synthesis`
  keeps the fixed centres) through `Biquad::retune`, so the filter history survives and a turn bends rather than clicks; maps
  `attack` log-spaced `MIN_ATTACK_MS * (MAX_ATTACK_MS/MIN_ATTACK_MS)^attack_pos` and `release` as before. `process` reads the
  two coefficients once per block and uses attack when `filtered.abs() > *env`, else release — the compressor's follower shape,
  no allocation. `impl Effect` maps `knobs[4] → q`, `knobs[5] → attack`. Rulings: `#[allow(clippy::too_many_arguments)]` on the
  inherent `set` (eight arguments with `self`; the flat signature is the plan's), one arg per face control in catalogue order;
  the existing `release_smooths_the_envelope_follower` now charges the follower and measures the decay (the rise it used to
  measure is `ATTACK`'s job now, so with a symmetric 20 ms attack the old test could not tell the releases apart); the `Q` test
  asserts the neighbour bands drop and the centre/neighbour ratio more than doubles at `q = 1.0` rather than the centre rising,
  because a constant-0 dB-peak band-pass holds the centre gain at any `Q` (cost if wrong: none — the plan's claim is "narrows a
  single band's response"). Tests (13 inline in `vocoder.rs`, up from 10): new `sharper_q_narrows_a_single_band`,
  `faster_attack_rises_to_a_step_sooner`, `defaults_reproduce_the_fixed_q_and_symmetric_follower`; the `BANDS`/`band_centres`/
  level/shift/release tests pass with the new `(0.4, 0.4)` arguments. Gates: `cargo test --workspace` passed (154 test binaries
  ok), `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed.

- **Task P2 — the catalogue, the second page, and the live tests (2026-12-24).** `acid-app/src/effects.rs`: the vocoder's
  `knobs` is `["SOURCE", "MIX", "SHIFT", "RELEASE", "RES", "ATTACK"]`, `launch[4] = 0.4`, `launch[5] = 0.4`, `says` names
  `RES` and `ATTACK`, `knob_count()` 4 → 6, `pages()` 2 (the catalogue pin and the new `says` assertion updated in the
  `effects.rs` unit test). `acid-app/src/ui/mixer_panel.rs`: `VocoderKnob::ALL` has six variants in saved order (`Res` and
  `Attack` appended, `is_dial()` true for the five dials and false for `Source`, new ids `mix-vocoder-res`/
  `mix-vocoder-attack`, new tips `VocoderRes`/`VocoderAttack`); `VocoderCell` treats `Res`/`Attack` as plain 0…1 percentage
  dials like `MIX`/`SHIFT`/`RELEASE`. `draw_vocoder_row` takes `page` and `key` (the compressor's F3 signature) and draws the
  page's dials: page 1 = `Mix`/`Shift`/`Release`, page 2 = `Res`/`Attack` plus one blank cell; `SOURCE` stays at
  `extras[0]`, `MOD` at `extras[1]`, and the `1/2` `page_key` goes at `extras[2]` with id `mix-vocoder-page`, keeping the
  `SOURCE`/`MOD`/`ON` ids stable across pages. The learning overlay (`draw_band`) maps the vocoder's visible cells through
  the dial order at the current page offset (`dials.nth(base + i)`) and skips the blank page-2 cell, so a learn pick teaches
  the knob the cell shows. `acid-app/src/ui/tips.rs`: added `Control::VocoderRes` and `Control::VocoderAttack`. Ruling: the
  vocoder's pages are filled from its five dials (`MIX`/`SHIFT`/`RELEASE` then `RES`/`ATTACK`) rather than a raw
  `knobs[base..base+3]` slice, because `SOURCE` is knob 0 but is drawn as the key at `extras[0]` — the plan's page split is
  the source of truth (cost if wrong: none — the catalogue is still `[SOURCE, MIX, SHIFT, RELEASE, RES, ATTACK]` and the
  learn overlay uses the same dial order). `acid-app/tests/vocoder_live.rs`: new
  `the_page_key_flips_to_res_and_attack_and_they_write_the_last_two_knobs` (the `1/2` key flips to `RES`/`ATTACK`, page 2
  hides the page-1 captions and keeps `DEVICE`/`MOD`/`OFF`, the dials write `knob(4)`/`knob(5)`, the first four knobs and the
  rack row stay put, the blank cell writes nothing); all 15 existing tests stay green. Gates: `cargo test --workspace`
  passed, `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed.

- **Task P3 — the book and the gates (2026-12-24).** `docs/guide/src/33-the-vocoder.md`: the face section is now five dials over
  two pages — the table gains `RES` (page 2, the band-pass sharpness: wide bands at the left leak a note through every band,
  sharper shapes a lone note, the top of the travel rings) and `ATTACK` (page 2, the envelope follower's attack, a fast catch at
  the left to a slow swell at the right) and the `1/2` row (page 1 `MIX` `SHIFT` `RELEASE`, page 2 `RES` `ATTACK` with the third
  cell blank); the old "Three knobs, two keys" intro became "Five dials over two pages, the `SOURCE` key, the `MOD` door, the
  `1/2` page key and `ON`". A paragraph says the page is a **view, not a setting** (`SOURCE`/`MOD`/`ON` keep their places, it is
  never saved or learnable, and it returns to page 1 when the kind changes), the launch line now names the default `RES` Q of 4
  and a 22 ms `ATTACK`, "Sixteen bands" says `ATTACK` sets the rise and `RELEASE` the fall and `RES` the log-spaced band Q 2–12
  (banks re-tune in place keeping their state), and "Learning and saving" says `KNOB 1` through `KNOB 6` for the five dials and
  the `SOURCE` key with only the first three in the shipped templates. A new picture, `docs/guide/src/img/vocoder-face-page2.png`
  (page 2: `RES` `ATTACK`, `1/2` lit), sits under the intro with the retaken `vocoder-face.png` (page 1 with the plain `1/2`
  key). The now-false "two-page kinds" claims in the other guide pages were corrected with it: `25-the-effects.md`'s "at most
  three keys" and three two-page kinds, its `VOCODER` table row (`RES`, `ATTACK` over two pages; `SOURCE`, `MOD`, `1/2`) and
  its `VOCODER` section, the `AMP` section's "the other two", `24-the-mixer.md`'s "three kinds that add a second page", and
  `20-reference.md`'s page-key caption list and vocoder key line. `docs/guide/check.sh`: the page-33 loop gained `RES`, `ATTACK`,
  `1/2` and the page-2 image reference; the revision loop pins the two page-2 rows, the `1/2` row, the `**second page**` sentence
  and `**view, not a setting**`, the `RES` Q paragraph and `KNOB 1` through `KNOB 6`; `gone` guards keep "Three knobs, two
  keys", "it and the three dials are learnable", "the two kinds that show more than three controls", "the two kinds that add a
  second page" and "page-2 `MAKEUP` is the other" out. `docs/guide/src/img/README.md` records the round-3 session
  (`Xvfb :240`, `getdisplaygeometry` `2000 1400`, `getwindowgeometry` `1960x1340`, fresh
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-vocoder-p3`, `MIX` 1828,1126, `TRACK` slot 1 heading 130,840, picker `VOCODER` 980,1186,
  `SOURCE` key 65,874 once, `1/2` key 195,874), updates the `vocoder-face.png` row and adds the `vocoder-face-page2.png` row; the
  debug app and `Xvfb :240` were killed and `pgrep` confirmed only the human's release instance remained. Gates:
  `cargo test --workspace` passed, `cargo clippy --workspace --all-targets -- -D warnings` passed, `cargo fmt --check` passed,
  `./docs/guide/check.sh` printed `guide: ok`.
