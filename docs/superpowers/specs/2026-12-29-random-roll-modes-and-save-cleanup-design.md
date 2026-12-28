# Random roll modes, per-device random settings, and save-format cleanup — design

## Intent and why

Phase 61 has two pieces of work on one branch (`phase-61-random-modes-and-save-cleanup`), kept as separate
plans/tasks:

1. **MONO/POLY roll mode + per-device RANDOM settings.** The player wants the `RANDOM` box to generate not just
   chord progressions but also single-note lead lines on the devices whose `NOW` currently writes chords. A small
   `MONO`/`POLY` key goes bottom-left in the `RANDOM` box, like the LFO boxes' wave selector. At the same time the
   `RANDOM` box's `DENSITY` and `SCALE` become **per-device** settings (they were the only RANDOM-box controls saved
   session-wide), and chord `DENSITY` goes all the way up to the grid size instead of stopping at 8 chords.
2. **Save-format cleanup (separate task/plan).** The player is the only consumer and does not want the accumulated
   save-version migration/legacy-compatibility debt kept: remove the per-version upgrade machinery and legacy fields
   from `persist.rs`, keeping only one current format where missing fields pick up defaults. Old song files must still
   load without crashing (defaults for absent fields; an unreadable file is still a clean `Result`/notice, never a
   panic).

## Goals

- **Per-device RANDOM settings:** `DENSITY`, `SCALE` and the new block mode are stored per device in
  `SavedDevice` (`SavedRandom { density: f32, scale: u8, mono: bool }`, serde default: `0.5`, `0` = `CHROM`, `false` =
  `POLY`) and mirrored in that device's `SharedState`; `PanelState.density`/`scale`/`scale_knob` and `PanelEdit` drop
  their copies and the `RANDOM` box reads/writes the focused `SharedState` directly. `SavedState.density`/`scale` are
  removed; old files without per-device values open every device on the defaults. `SAVE_VERSION` bumps once for the
  new field.
- **Block mode (`RandomMode::{Poly, Mono}`):** stored per device (`SharedState::random_mode`/`set_random_mode`, saved
  as `SavedRandom::mono`), default `POLY`. It exists only on the five kinds whose `NOW` currently writes chords:
  `PolySampler`, `Fm`, `Juno`, `Tx81z`, `RePlayer` (an exhaustive `DeviceKind` helper/table owns this list). No
  `_` arm, no `==` on catalogue enums.
- **Selector face control:** a small bottom-left key in the `RANDOM` box (same size/inset as an LFO box's wave
  selector spare key: `boxed::heading_width`/spare width × 14 design px, bottom inset 4) on those five kinds only.
  Caption is the current mode `POLY` (default, unlit) or `MONO` (lit, non-default), like the LFO shape key; clicking
  toggles it and marks the session dirty. Stable id `random-mode`. **Player ruling revised:** every control in the
  `RANDOM` box is MIDI-learnable — `REPEAT RANDOM`, `BARS`, `NOW`, `DENSITY`, `SCALE` (CHOPPER's `AMOUNT` already
  is) and the `POLY`/`MONO` key — via the normal `LEARN` outline/pick flow with the new
  `PerformanceTarget::RandomBox { device, control: RandomBoxControl }` target family (saved as
  `SavedTarget::RandomBox`); shipped mapping templates stay unchanged. (The earlier face-only ruling is superseded.)
- **RANDOM box learnability (plan 03):** `RandomBoxControl::{RepeatRandom, Bars, Now, Density, Scale, Mode}`: kinds
  Toggle / Selector(16) / Trigger / Dial / Selector(6) / Toggle, all device-scoped, mapping section Pattern; `NOW` is a
  one-shot request drained by `main` sharing the face randomise helper; `SAVE_VERSION` 54 → 55.
- **MONO generation (`randomise::randomised_mono`):** a fresh single-note lead line in the roll's note half: the bar's
  in-bar notes are cleared, notes held outside a narrower bar are kept, `pattern.steps` is left untouched, and for
  each grid cell in `0..len` a single-cell note is placed with probability `density` (same 1000-tick resolution as
  the step randomiser), pitch chosen from `scale.members()` in the roll's home register (C2–B3, MIDI 36–59), at least
  one note guaranteed. Deterministic by seed; density 0 → one note, density 1 → one note on every cell; no two notes
  overlap.
- **Chord density to grid size (`randomise::randomised_chords`):** keep the existing sparse tiers below 2/3
  (`< 1/3` → 2 chords, `< 2/3` → 4 chords), then from 2/3 to 1 ramp the chord count from 8 up to the grid size
  (`pattern.len()`: 12/16/32, one chord per cell at 100%); chord count is clamped to the bar and at least one chord
  always lands. At 100% on `1/32` this is 32 three-note chords (96 notes) inside `MAX_NOTES` 128. Chord voicing,
  scale harmony, smooth voice-leading and out-of-bar note preservation are unchanged.
- **Mode controls both random actions:** `NOW`/`actions::randomise` and `REPEAT RANDOM`'s `Runner` use
  `randomised_chords` on the five chord kinds when the device is `POLY` and `randomised_mono` when `MONO`; all other
  kinds keep `randomised`/`randomised_slices` unchanged. The mode is read from the device's `SharedState` (the
  `REPEAT RANDOM` runner runs per device, so every rack device follows its own saved mode).
- **Tooltips per device and mode:** `NOW`, `DENSITY`, `SCALE`, `REPEAT RANDOM` and the new mode key get dynamic
  tooltips chosen by `DeviceKind` and mode (step line on Acid/Sampler; slice pattern on CHOPPER; chord progression up
  to grid size or single-note lead line on the five chord kinds; mode key explains POLY vs MONO and what clicking
  switches to). Static `tips::Control` entries stay valid defaults for generic/help use; a dynamic tip helper
  (`tips::hover_tip`/per-feature `Tip` builders) is used by `random_box::draw`; tips unit tests pin title/text
  distinctness, ASCII and keyword content.
- **Save-format cleanup (plan 02):** remove `SavedState::upgraded` and every version-gated upgrade function, legacy
  fields (`cc_map`, top-level first-device mirrors `bank`/`knobs`/`swing`/`kit`, legacy reverb/delay/knob-shape/target
  forms), legacy migration helpers/aliases, and all old-version migration tests; keep the current format's field names
  and serde defaults for missing fields; old/unknown/minimal files still load without panicking (missing fields
  default; clean `LoadError` notice for unparseable data; `Rack::from_saved` handles an empty `devices` list safely).
  The long version-history comment becomes a single current-format statement. Filesystem store migrations
  (sound/patch/break folders) are not save-version compatibility and stay unless separately requested.
- **Guide, pins, help, screenshots, review:** update guide pages and `docs/guide/check.sh` pins/gone guards for the
  mode key, per-device RANDOM settings, chord density to grid size, tooltips and save-format behaviour; record the
  help-card decision; retake affected screenshots only after the player checks the new face control; finish with a
  fresh independent read-only review and a PR against `main`.

## Non-goals

- No new MIDI learn targets, saved-target bytes or shipped-template changes (player ruling: no MIDI learn for the mode
  key).
- No change to the modulation/LFO/audio engines, pattern/roll playback behaviour, CHOPPER slice randomiser, step
  randomiser, mixer, top strip, transport row or DRUMS face.
- No change to the shipped sound/patch/break store layouts or their folder migrations.
- No per-device migration of old session-level `density`/`scale` (old files pick defaults, per the player's no
  backwards-compatibility direction).

## Layout

- `RandomBoxLayout` gains the mode key rect (empty for non-chord kinds and `DRUMS`) at the bottom-left of the
  `RANDOM` box's heading column, matching the LFO wave-selector spare key geometry. It does not overlap the `RANDOM`
  title or the right-aligned bottom-row controls (`NOW`/`DENSITY`/scale or `AMOUNT`), which already leave the
  bottom-left under the heading open.
- `DENSITY`/`SCALE` dials keep their cells and painting; they now read/write the focused device's `SharedState`
  atomics instead of `PanelState` copies.

## Tests

- State/persist: `SharedState` per-device random density/scale/mode round-trip and defaults (`0.5`/`CHROM`/`POLY`);
  `SavedDevice.random` serializes after `repeat_random`, round-trips density/scale/mono, old/missing fields default
  per device; `SavedState` no longer has density/scale; per-device values survive rack save/load and are independent
  across devices; `SAVE_VERSION` pinned.
- Randomisers: `randomised_mono` deterministic, density counts (0 → 1 note, 1 → grid size), single-cell non-overlapping
  notes inside the bar, scale/range, steps untouched, held notes outside narrower bar kept; `randomised_chords` density
  curve counts at `<1/3`, `1/2`, `2/3`, between, `1.0` = grid size, chord per cell at 100%, held notes/voicing/determinism
  unchanged; actions choose chords vs mono by device SharedState mode and REPEAT RANDOM runner does the same per device.
- Face: mode key appears only on the five chord kinds (and not Acid/Sampler/Drums/Chopper), caption/light toggles
  POLY/MONO, click toggles `shared.random_mono` and dirty, no learn outline/pick/target, tooltip title/text per mode;
  dynamic tooltips for NOW/DENSITY/SCALE/REPEAT RANDOM across device categories; fit/no overlap at
  700×400/0.65×/1.0×/1.6×; DENSITY/SCALE dials write the focused device's SharedState and switching devices shows
  each device's own values.
- Save cleanup: current-format round-trip/sanitize tests retained; legacy migration tests removed; stripped/unknown
  old-format JSON loads with defaults or returns a clean error without panic; `Rack::from_saved` with empty `devices`
  is safe; `cargo nextest`, clippy, fmt, `./docs/guide/check.sh` green.
