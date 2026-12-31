# Mutator effect — design

**Intent.** Add a new effect kind, `MUTATOR`, recreating the Behringer Mutator — itself a clone of the
1990s Mutronics Mutator: a stereo pair of 24 dB/oct resonant low-pass filters, each with an envelope
follower (sensitivity, attack, release, `ENV`/`GATE`, internal or external sidechain source) and a
4-waveform LFO (0.1–100 Hz, depth, VCF/VCA/BOTH destination), plus a VCA, LFO link normal/invert,
cutoff, resonance and a bipolar envelope sweep. Its signature sounds are the envelope squelch,
gated filtering keyed from another track, and stereo sweeps/auto-panning from the linked/inverted
LFO.

**Approaches considered.**

- **A — three pages, Mutator core (chosen).** Widen the effect slot from six to nine knobs (three
  pages of three) with a mode byte for the LFO destination. Nine dials cover cutoff, resonance,
  bipolar envelope sweep, sensitivity, attack, release, LFO rate, LFO depth and waveform; the two
  spare keys are `ENV`/`GATE` and the LFO destination (`VCF`/`BOTH`/`VCA`). The VCA is always in and
  the stereo pair always runs the right side's LFO inverted. External sidechain, the link
  in/out & normal/invert switches, VCA bypass and self-oscillation above the ladder's stable edge
  are not on the face this round.
- **B — three pages + sidechain.** Same knobs, but spend a key on a `SRC` door (`INT`/`EXT`, using
  the existing sidechain card) and fix the LFO destination/VCA. Rejected for this round: the
  destination gives tremolo/auto-pan and the internal follower is the main sound; EXT can be a
  follow-up.
- **C — full panel.** A fourth page or a second mode mechanism for destination, link and source.
  Rejected: more face friction and storage for controls whose effect is smaller than the core.

## Goals

- Ship `EffectKind::Mutator` appended after `Robot` at index 14 (fifteen kinds; no existing kind
  moves), with nine captions and three pages of knobs, two switch rects (one state key + one
  destination cycle key), `ON`, and the normal `SEND`/`INSERT` routing toggle.
- A musically faithful core: dual 24 dB/oct resonant low-pass filters, envelope follower with
  sensitivity/attack/release and `ENV`/`GATE`, bipolar envelope sweep, 4-waveform LFO with depth
  and `VCF`/`BOTH`/`VCA` destination, and VCA. The right channel runs the linked LFO inverted, so a
  mono send comes back stereo (opposite filter sweeps and auto-pan).
- Widen effect slots generically from six to nine knobs and add a slot `mode` byte, with a
  `SAVE_VERSION` 59 migration so version-58 documents (six-float slot knobs, no mode field) open
  with the extra three positions zeroed and mode `0`.
- A fresh `MUTATOR` pick resets to its launch positions, `ENV` mode, destination `VCF`, page 1.
- Guide page and pictures describe the new control surface and the extra page; every gate green.

## Non-goals / anti-goals

- No external/sidechain envelope source (`EXT`) on the Mutator this round; the follower reads its
  own input only. The compressor/vocoder sidechain seam is unchanged.
- No `LINK IN/OUT`, `LINK NORMAL/INVERT`, or `VCA IN/OUT` switches: the LFO is always linked and
  the right side always inverted; the VCA is always in.
- No self-oscillation runaway: `LadderFilter` sits at the stable edge of self-oscillation at
  `RESO = 1`.
- No fourth knob page, no new `PerformanceTarget`, no shipped template edit, no change to the
  effect-band layout or default slots, no new device kind.
- No change to existing effect audio, existing kinds' knobs/pages/routing, or the band's save
  contract beyond the additive nine-knob/mode widening.

## Constraints

- Repo conventions in `AGENTS.md`: one catalogue per control; no `_` arm on a catalogue enum; no
  `==` on a catalogue enum; no font glyphs (all captions ASCII); no allocation or lock on the audio
  path after construction; the save file is a contract; guide and screenshots travel with code.
- `EffectKind::ALL` order is a save-file fact; `Mutator` is appended at 14.
- Effects are wet-only (the slot's routing makes the mix); off is exact silence; `process` writes
  only its caller's buffers.
- The Mutator uses the existing `acid_core::filter::LadderFilter` (4-pole ZDF resonant low-pass,
  same as the 303) per side; each channel is a `[LadderFilter; 2]` laid out once in `new`.
- The audio contract stays mono in / stereo out; inserts fold the stereo return to mono as every
  other effect's does.
- Gates after every code task: `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; the guide task also
  runs `./docs/guide/check.sh`. Never leave `takka-acid` or `Xvfb` running.

## Design

### Engine — `acid-core/src/effects/mutator.rs`

`Mutator` implements `Effect` (delegating to inherent `set`/`process`/`is_silent`/`clear`, the
existing pattern) and takes `EffectParams`'s nine knobs, `switches[0]` (`false` = `ENV`, `true` =
`GATE`) and `mode` (a `Destination` index). `switches[1]` is unused by this kind.

**Control mapping (exact constants).**

| Knob | Caption | Mapping |
|---|---|---|
| 0 | `CUTOFF` | base cutoff `30 Hz … 12 kHz` logarithmically |
| 1 | `RESO` | `LadderFilter` resonance `0…1` (stable edge at 1) |
| 2 | `ENV SWP` | bipolar: `(pos*2 - 1) * 4` octaves (centre 0.5 = zero) |
| 3 | `SENS` | follower input gain `0.5 … 64` logarithmically; also sets the gate threshold (`drive >= 1`) |
| 4 | `ATTACK` | `1 ms … 2000 ms` logarithmically |
| 5 | `RELEASE` | `10 ms … 5000 ms` logarithmically |
| 6 | `RATE` | LFO `0.1 … 100 Hz` logarithmically |
| 7 | `LFO DEP` | `0…1`; cutoff modulation ±4 octaves at 1, and VCA modulation depth 1 at 1 |
| 8 | `WAVE` | 4-step detent: `TRI`, `SQR`, `RAMP+`, `RAMP-` |

`Waveform` and `Destination` are catalogues in the mutator module (`ALL`, `index`, `from_index`,
`label`; `Waveform` also `from_position`/`position`/`at(phase)`), the one answer to the detent and
mode index mappings. `Destination::ALL` is `[Vcf, Both, Vca]` with `Vcf` at index 0 as the default.

**Signal path.** Per sample, the control signal is the input's absolute value. `drive =
(|input| * sens_gain).min(1.0)`. In `ENV` mode the follower target is `drive`; in `GATE` mode the
target is `1.0` when `drive >= 1.0` else `0.0`. The follower moves toward the target with an
attack coefficient when rising and a release coefficient when falling (`1 - exp(-1/(ms*sr))`).

The two channels are identical filters fed the same input. Each channel's filter cutoff is
`base * 2^(env*env_sweep_octaves ± lfo*depth*4)` (plus for the left, minus for the right, so the
right side is the linked LFO inverted) when the destination includes VCF, clamped to
`30 Hz … 0.45*sr`. Each channel's VCA gain is `env`; when the destination includes VCA, it is
multiplied by `1 - depth*(1 - unipolar_lfo)` where the unipolar wave is `0.5*(lfo+1)` (right uses
the inverted wave, which swaps the two sides' levels). The output is `filtered * vca` per side.

The LFO is free-running from phase 0; the waveform values are `-1…1`: triangle starts at 0 rising,
square is +1 for the first half, `RAMP+` is `2*phase-1`, `RAMP-` is `1-2*phase`. Switching off
clears both filters and the follower and writes exact silence; `is_silent` uses the shared
`SILENT_RUN`/`SILENCE` rule over the outputs and input. `process` allocates nothing.

### Face

The Mutator row is drawn by a dedicated `draw_mutator_row`, like the compressor and vocoder rows:

- Knob cells show the current page's three captions (`(page-1)*3 .. +3`), writing knobs 0–8.
- Page 1: `CUTOFF` `RESO` `ENV SWP`; page 2: `SENS` `ATTACK` `RELEASE`; page 3: `RATE` `LFO DEP`
  `WAVE`.
- `extras[0]`: `ENV`/`GATE` state key (`KindSwitch { on: "GATE", off: "ENV" }`, switch 0).
- `extras[1]`: destination cycle key showing `VCF`/`BOTH`/`VCA`, always lit like the vocoder's
  `SOURCE` key; a click advances the slot's `mode` (wrapping).
- `extras[2]`: the page key. Two-page kinds keep the existing `1/2` caption and flip; three-page
  kinds paint `{page}/3` (`1/3`, `2/3`, `3/3`) and wrap 1 → 2 → 3 → 1. The key is a view, not a
  saved setting, and `PanelState::effect_page` resets to 1 when the kind changes.
- `ON` and the track row's `SEND`/`INSERT` routing toggle are the existing shared controls.
- `MutatorCell` snaps `WAVE` with `Waveform::from_position`, formats `ENV SWP` as a signed
  percentage and `WAVE` by its label; other dials show percentages.
- Picking `MUTATOR` resets all nine knobs to launch, the two switches dark and mode `VCF` (extend
  `EffectSlot::set_kind`'s reset branch to reset switches and mode for every `resets_knobs` kind).

**Launch:** `[0.45, 0.35, 0.65, 0.5, 0.15, 0.15, 0.4, 0.25, 0.0]` — cutoff ~445 Hz, moderate
resonance, +1.2 octaves of envelope sweep, mid sensitivity, a few ms attack and ~25 ms release,
~1.6 Hz LFO at quarter depth, triangle. Mode 0 (`VCF`), switches `[false, false]` (`ENV`).
`resets_knobs: true`, `routable: true`, `is_midi: false`.

**Learning and automation.** All nine knobs are learnable and automatable through the existing
`EffectKnob`/automation knob indices 0–8 (the generic loop already derives from `FX_KNOBS`); the
`ENV`/`GATE` key is learnable as `EffectSwitch` index 0. The destination cycle key is a
door/selector like `SC`/`MOD`, not a learn target. No new `PerformanceTarget`; the shipped
templates' focused `KNOB 1–3` mappings stay unchanged. The page key is a view and is not saved or
learnable.

### Slot, parameters and save format

- `acid_core::effect::MAX_KNOBS` becomes 9 (app `FX_KNOBS` follows); `EffectParams` gains
  `mode: u8` (the kind's mode byte, 0 for every kind that does not use it).
- `EffectSlot` gains `mode: AtomicU8` with `mode()`/`set_mode()`; `ResolvedSlot` carries
  `knobs: [f32; FX_KNOBS]` and `mode: u8`. `ResolvedSlot::params()` builds `EffectParams` once so
  the mixer's written-out engine arms cannot drift.
- `SavedSlot.knobs` becomes `[f32; FX_KNOBS]` with a tolerant deserializer that accepts a shorter
  array (version-58's six floats) and pads the remaining positions with `0.0` (the inert positions
  of every pre-Mutator kind). `SavedSlot` gains `mode: u8` (default 0; after `switches`, before
  `sample`). `SAVE_VERSION` becomes 59. `sanitize_slot` clamps the Mutator's mode to
  `Destination`'s range and resets mode to 0 for other kinds.
- Every existing kind's catalogue `knobs`/`launch` arrays are padded with three empty captions and
  `0.0` positions; existing kinds' captions, page counts (1 or 2), and launch values are unchanged.

### Guide and pictures

New page `docs/guide/src/41-the-mutator.md` (in `SUMMARY.md` under Part II, cross-referenced from
`25-the-effects.md`), covering the signal path, the three pages, the `ENV`/`GATE` and destination
keys, launch/reset, learning/saving, and the non-goals (no EXT sidechain, VCA always in, right side
always inverted). Update the counts/kind lists in `25-the-effects.md`, `24-the-mixer.md`,
`20-reference.md`, `29-performance-templates.md`, `33-the-vocoder.md`, `34-the-robot-voice.md`,
`README.md`, and `docs/guide/check.sh` pins. New pictures `mutator-face.png`,
`mutator-face-page2.png`, `mutator-face-page3.png`; retake `effect-picker.png` with fifteen rows;
record all sessions in `docs/guide/src/img/README.md`.

## What is left to the builder

The exact constants, caption/launch values, signatures, test names, save-migration test, live
panel test cases, guide pins and screenshot commands are in
`plans/phase 74/01-mutator-effect.md`. No open player-facing decision remains.
