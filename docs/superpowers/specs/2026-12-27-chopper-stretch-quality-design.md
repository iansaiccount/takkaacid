# The CHOPPER's `STRETCH` quality — `HI-Q` and `LIVE` — design

## Intent and why

The CHOPPER's `STRETCH` mode currently prepares a pitch-preserving rendering of the whole break with Signalsmith
Stretch on the UI thread for the current `SPEED`, tempo, `TUNING` and `TRANS` key, and plays slices from that prepared
copy. That gives good sound with no stretch work in the audio callback, but it costs a whole-break render on every key
change, holds an extra copy of the break in memory, falls back to tape speed until the rendering is ready, and cannot
move a slice that is already sounding when tempo or a control changes.

The player wants the CHOPPER to be able to use the new pure-Rust WSOLA live engine (the engine phase 56 built behind
`LiveStretch` for the pitched sample players) as well as the existing Signalsmith path, exposed as two quality options:
**`HI-Q`** (the current prepared Signalsmith rendering) and **`LIVE`** (per-voice WSOLA in the audio callback). The
guide must explain the differences between the two so the player can choose.

The two options are a trade, not one strictly better than the other:

- **HI-Q** — Signalsmith Stretch, pre-rendered on the UI thread. Best sound quality. Zero stretch DSP in the audio
  callback. Costs UI-thread work on each key change and an extra stretched copy of the break in memory (up to twice
  the break at `HALF`). Tempo and `SPEED` changes affect the next note; `TUNING`/`TRANS` and the pitch LFO still act
  on the sounding voice, and automated `TUNING` falls back to tape speed; notes fall back to tape speed while a new
  rendering is not ready.
- **LIVE** — the WSOLA/granular engine, per voice on the audio callback. No pre-rendering, no extra sample copy, no
  C++ on the callback, and every control change applies to a slice already sounding. Costs bounded audio-thread CPU
  per sounding voice (measured phase 56: ~24 ns per output sample per voice when tempo equals pitch, ~400 ns worst
  case — about 20% of one core for ten voices at 48 kHz). Sound is granular WSOLA, not spectral Signalsmith.

## Goals

- Give the CHOPPER two quality modes for `STRETCH`: `HI-Q` (the existing prepared Signalsmith path) and `LIVE` (live
  per-voice WSOLA). With `STRETCH` off both modes play the existing tape-style `SPEED` path unchanged.
- Add a `QUALITY` face key beside the `SPEED`/`STRETCH` mode key, showing `HI-Q` or `LIVE`, lit when `LIVE`, default
  `HI-Q`. It is **not** MIDI-learnable; it adds no `PerformanceTarget` or saved-target entry and no shipped controller
  template change (player ruling).
- `LIVE` reuses the `VoicePool`'s existing preallocated `Wsola` engines (every sample `Voice` already owns one), so
  enabling it allocates nothing and needs no new engine, dependency or licence change.
- `STRETCH` and quality are sampled at note-on, like `SPEED`: a sounding slice keeps the mode and quality it was struck
  with. In `LIVE`, live tempo, `SPEED`, `TUNING`, `TRANS` and pitch LFO changes apply to a slice already sounding (the
  sampler family's `STRETCH` rule), with pitch changes leaving duration to tempo. In `HI-Q`, tempo and `SPEED` changes
  prepare a new rendering and affect the next note, while `TUNING`, `TRANS` and the pitch LFO keep acting on the
  sounding voice exactly as today (repitching it, and drifting its duration slightly); automated `TUNING` keeps its
  existing fallback to tape speed.
- Save data moves from `SAVE_VERSION` 50 to 51: append `SavedChopper.stretch_live` (bool, serde default false =
  `HI-Q`) after `stretch`, so every existing session opens unchanged and pinned bytes/field order are updated. `HI-Q`
  is the default for new choppers too.
- The guide (`36-the-chopper.md` and the reference/face pages), tips, pinned facts, screenshots and tests describe and
  prove both modes and the differences between them.

## Non-goals

- No quality selector or `HI-Q` rendering for `SAMPLER`, `POLYSAMPLER` or `RE-PLAYER`; this round is CHOPPER-only.
- No new stretch algorithm, dependency, licence change, FFT or streaming Signalsmith instance; no change to the
  `LiveStretch`/`Wsola` algorithm or its existing sample-player behaviour.
- No MIDI learn target, saved-target byte, controller-template binding or automation lane for quality.
- No change to `STRETCH`'s meaning or saved field, `SPEED`'s `HALF`/`NORM`/`DOUBLE` detents, the break card/banks,
  `REPEAT RANDOM`/`BARS`/`AMOUNT`, or the `HI-Q` sound and fallback rule when `HI-Q` is selected.
- No `LIVE` quality on a non-`STRETCH` path; tape `SPEED` is not routed through WSOLA.
- No continuous quality crossfade or mid-note quality switch.

## Constraints from the repository

- Audio callback: no heap allocation, lock, decode or C++ call. `LIVE` runs the existing preallocated `Wsola` (built
  in `Voice` construction, which is off the audio thread); `HI-Q` stays UI-thread only. Prove with `no_alloc`.
- Save file is a contract: append one field, bump `SAVE_VERSION` `50 → 51`, keep all existing field names, order and
  meanings; old documents open `HI-Q`. `tests/persist.rs` pins the order/bytes and old-document fallback.
- Catalogues and conventions: `ChopperControl` stays the four learnable controls in saved-target order (`Speed`,
  `RepeatRandom`, `Amount`, `Stretch`) — quality is a face-only two-state control with its own small catalogue for
  caption/read/write/tip, not a `ChopperControl` variant; every exhaustive match is written out with no `_` arm; no
  second mapping of the Hi-Q/Live question between face, state, save and engine.
- Face: ASCII only (`HI-Q`, `LIVE`), no font glyphs; geometry derived from existing layout constants; keys must not
  overlap the right-hand `RESET`/`REPEAT RANDOM`/`BARS` cluster at the design size and at small scales.
- The guide is the documentation: changed behaviour edits the CHOPPER page and the reference/face pages in the same
  push; `docs/guide/check.sh` pins the new facts; affected screenshots (`chopper-face.png`, and `help-card.png` if the
  chopper help line moves) and `img/README.md` rows travel with the code.

## Approaches considered

1. **Face shape: separate `QUALITY` key beside the existing `STRETCH` toggle (chosen).** Keeps `STRETCH`'s label,
   click behaviour, saved meaning and learnable target untouched; quality only changes what `STRETCH` does and is
   retained while `STRETCH` is off. `HI-Q`/`LIVE` is a two-state key with its own captions.
2. **One three-state mode key `SPEED` / `LIVE` / `HI-Q`.** Folds everything into one control, but changes the
   existing key's click behaviour from toggle to stepper/cycle, changes the saved `STRETCH` field's meaning and
   complicates the existing toggle learn target. Rejected by the player in favour of shape 1.
3. **Streaming Signalsmith per voice as `LIVE`.** Rejected: C++ and a large per-voice workspace on the callback, ~120 ms
   STFT window latency smearing slice attacks, and the WSOLA engine is already built and wired into every sample voice.
4. **Live-control rule: `LIVE` follows live controls while sounding (chosen).** Uses `VoicePool`'s existing per-block
   re-state of `tempo_speed`, `stretch`, tuning/transpose and per-sample pitch ratio; matches the sampler family's
   `STRETCH` rule and gives `LIVE` its performance value. Keeping note-on snapshots for both modes was considered
   (parity with today's CHOPPER rule) but would require a per-voice tempo snapshot that fights the pool's one
   `tempo_speed` field and loses the live advantage; `HI-Q` keeps the note-on snapshot.
5. **Default quality: `HI-Q` (chosen).** Preserves the current `STRETCH` sound and every existing session; `LIVE` is
   opted into for performing. `STRETCH` still launches off, so the default only matters once `STRETCH` is turned on.
6. **Quality learnable through `LEARN`.** Player ruled no; face-only control, templates unchanged, no new
   `PerformanceTarget` variant or `ChopperControl` entry.

## Design

### Quality model

- One two-state quality value on `SharedState` (`chopper_live: AtomicBool`, default false = `HI-Q`; accessors
  `chopper_live()`/`set_chopper_live(bool)`) and one on the engine side (`ChopperMachine`/`Chopper` know whether
  `LIVE` is selected). One small app-side catalogue in `chopper_control.rs` (a `ChopperQuality` enum or equivalent with
  `ALL`, captions `HI-Q`/`LIVE`, read/publish, ASCII tips) owns the face text and the state mapping; `tips::Control`
  gains the quality tip(s), distinct from `ChopperStretch`/`ChopperSpeedMode`. No `ChopperControl::ALL` change, no
  `PerformanceTarget::Chopper` arm, no saved-target index change.
- `STRETCH` off: quality is saved and shown but has no effect; both modes play tape `SPEED`.
- `STRETCH` on, `HI-Q`: existing path exactly as today — `chopper_stretch::prepare`/`pump` prepares the whole-break
  Signalsmith rendering for the current `SPEED`/tempo/`TUNING`/`TRANS` key, the break's `ChopperStretch` Arc is
  attached to the renderer, and `start_voice` uses the scaled rendition at `NATIVE_HZ`; a missing/stale rendition falls
  back to tape speed. `pump` skips preparing while `LIVE` is selected (no wasted UI render): a matching prepared
  rendering stays in place, and if the key changed during `LIVE`, switching back to `HI-Q` renders on the next pump and
  notes fall back to tape speed until it is ready (the existing fallback rule). Sounding `HI-Q` voices keep today's
  behaviour: their tempo and `SPEED` are snapshotted at note-on (the prepared sample), while `TUNING`, `TRANS` and the
  pitch LFO still repitch the voice live, drifting its duration slightly.
- `STRETCH` on, `LIVE`: `start_voice` uses the original break and its slice `Region` (not the rendition), at
  `NATIVE_HZ`; the struck voice's existing WSOLA engine is active for the note. The engine's `tempo_speed` is
  `tape_speed(bpm, speed) = tempo_speed(bpm) * speed_ratio(speed)` and pitch ratio is the voice's existing
  `hz / root_hz` (from `TUNING`/`TRANS`/pitch LFO). So a slice lasts its span divided by `tape_speed` at the pitch the
  controls set — `HALF` twice the time, `DOUBLE` half, tempo scaling duration, `TUNING`/`TRANS` shifting pitch without
  changing duration — with no prepared copy and no pre-render wait.
- `ChopperMachine` keeps its `set_params`/`set_bpm`/`set_transpose`/`set_stretch` contract and adds the quality
  selector; its pool's `stretch` request is `stretch && live`, which `VoicePool::apply_settings` already re-states into
  every voice each block; `start_voice` also sets the claimed voice's live-stretch request before `note_at` so the
  note-on snapshot cannot race a service order. `set_bpm`/`set_params` push `pool.set_tempo_speed(tape_speed(bpm,
  speed))` so `LIVE` follows tempo and `SPEED` live. No per-block allocation; the `Wsola` engines already exist.
- Snapshot rules: `STRETCH`, quality and (in `HI-Q`) tempo/`SPEED` are sampled at note-on: a sounding slice keeps the
  sample/mode it was struck with, and the next note sees a new tempo/`SPEED` (or tape fallback until a new `HI-Q`
  rendering exists). `TUNING`, `TRANS` and the pitch LFO keep acting on a sounding `HI-Q` voice today, repitching the
  prepared buffer and drifting duration slightly. `LIVE`: `STRETCH` and quality are still snapshotted at note-on, while
  live tempo/`SPEED`/`TUNING`/`TRANS`/pitch-LFO changes move the sounding slice continuously; a slice's duration
  follows live tempo and pitch changes leave duration to tempo, as in the sampler family's `STRETCH`.
- No change to `ChopperStretch`'s key/`matches` check, `stretch_rate`/`rendered_len`, or the `stretch_offline`
  primitive; `chopper_stretch.rs` only gains the `LIVE` skip in `prepare`.

### Face, state and save

- Keep `STRETCH`'s upper-row key and its `STRETCH`/`SPEED` captions at the far left. Add the `QUALITY` key
  immediately to its right (same row/height, derived width from the existing key geometry): dark and reading `HI-Q`
  at launch/default, lit and reading `LIVE` when on; click toggles, marks the session dirty, and picks the hover
  tip for the current state. Quality is settable while `STRETCH` is off. It has no learn outline and pressing/click
  does not create a learn pick.
- `SharedState` additions: `chopper_live: AtomicBool`, `DEFAULT_CHOPPER_LIVE = false`, `chopper_live()` /
  `set_chopper_live(bool)`.
- Persist: append `SavedChopper.stretch_live: bool` after `stretch` with `#[serde(default)]`; `SAVE_VERSION = 51`;
  save/apply it for `Chopper`; old v50 documents open with `HI-Q`; update the field-order doc comment and pinned
  bytes tests.
- Renderer `service_chopper` passes the quality to the chopper each block alongside `set_stretch`; `chopper_stretch::
  pump` skips `LIVE` choppers.

### Documentation (the differences the guide must state)

`36-the-chopper.md` gains a clear `HI-Q` / `LIVE` subsection (and the face/session paragraphs mention the new key):

| | `HI-Q` (default) | `LIVE` |
| --- | --- | --- |
| engine | Signalsmith Stretch, spectral, prepared offline | WSOLA granular, per voice in the audio callback |
| sound | best quality; the existing `STRETCH` sound | good live quality; granular on hard transients/extreme rates |
| work | UI thread whole-break render on break/tempo/`SPEED`/`TUNING`/`TRANS` change; audio callback reads samples | audio callback only, per sounding voice; no UI render, no extra sample copy |
| ready | may fall back to tape until the rendering is prepared | immediate: no pre-render, no fallback |
| while sounding | tempo/`SPEED` changes affect the next note; `TUNING`/`TRANS`/pitch LFO repitch the sounding slice (drifting its duration slightly); automated `TUNING` falls back to tape | live tempo/`SPEED`/`TUNING`/`TRANS`/pitch-LFO changes move the sounding slice; pitch changes leave duration to tempo |
| memory | an extra stretched copy of the break (up to 2× at `HALF`) | tiny preallocated per-voice workspace |

Also update `20-reference.md`'s CHOPPER key/learn table (quality key not learnable), `10-performance-row.md` and
`04-the-face.md` where the upper row is described, the CHOPPER tips, `docs/guide/check.sh` pinned facts/gone guards,
the `chopper-face.png` (and `help-card.png` if it changes) screenshots with `img/README.md` rows, and the session
list (`What a session keeps`) to include quality. The README licence/dependency note stays true: no new dependency.

## Tests

- `acid-core/tests/chopper.rs`: `LIVE` `HALF`/`DOUBLE`/`NORM` duration and dominant pitch (matched to the existing
  `STRETCH` tests), timing of a slice; live tempo/`SPEED`/`TUNING`/`TRANS` changes move a sounding `LIVE` slice (pitch
  without changing duration), while `HI-Q` keeps its note-on tempo/`SPEED` snapshot and its existing live `TUNING`/
  `TRANS` repitch; `STRETCH` and quality sampled at note-on; `LIVE` at neutral `NORM`/tempo matches
  tape duration/pitch; empty/short breaks do not panic; existing `HI-Q` tests unchanged.
- `acid-app/tests/chopper_live.rs`: the face draws the `QUALITY` key reading `HI-Q` (dark) and `LIVE` (lit, dirty on
  click); quality is not learnable (no learn pick/outline, saved-target bytes unchanged); `LIVE` chopper renderer
  plays through WSOLA and `HI-Q` through the rendition/fallback; `pump` skips `LIVE` while `STRETCH` is on.
- `acid-app/tests/persist.rs`: v51 round-trip of `stretch_live`, pinned field order/bytes, v50 document opens `HI-Q`.
- `acid-app/tests/no_alloc.rs`: a `LIVE` + `STRETCH` chopper over 25 blocks with zero Rust allocator calls and no
  C++ stretch calls in the callback.
- Layout/tip tests: quality key does not overlap the upper-row right cluster at design and small scales; captions are
  ASCII and distinct; help/tips tests updated if the chopper help line moves.
- `./docs/guide/check.sh` green with the new pinned facts; screenshots retaken with the documented recipe and the
  process cleanup check (`takka-acid` and our `Xvfb` dead).

## What's left to the builder

The task breakdown, exact catalogue shape for the face-only quality control, key-width constant/layout derivation, tip
wordings, test fixture choices, and screenshot capture session. The design decisions above (separate `QUALITY` key,
not learnable, `HI-Q` default, `LIVE` follows live controls, CHOPPER-only scope, save v51 `stretch_live`) are the
rulings this plan is built from.

## Follow-up (not this round)

The player's ruling: add this to the CHOPPER for now; a later phase may extend the `HI-Q`/`LIVE` quality choice to all
the pitched sample players (`SAMPLER`, `POLYSAMPLER`, `RE-PLAYER`), which already run the WSOLA `LIVE` engine behind the
shared `STRETCH` control. That round is recorded in `plans/future/wishlist.md` and is not part of this plan.
