# Robot Voice — design

## Intent and why

The rack's `VOCODER` is a full tool: two pages of dials, five knobs over `SOURCE`, `MIX`, `SHIFT`, `RELEASE`,
`RES` and `ATTACK`. A player who wants the classic 1970s robot voice — a held synth chord talking in a
mechanical, speech-like voice — has to know which of those five dials produce that sound and how to feed a
speech modulator into the slot.

`ROBOT` is the simplified version: the same 16-band vocoder engine with a fixed 70s-robot setting, a small
face (`SOURCE`, `MIX`, `SHIFT`, `MOD`, `ON`), and setup guidance in the guide and its tooltips. It is the
same move as `PUMP`: a separate `EffectKind` whose defaults are the whole sound, picked from the effect list
without touching the full `VOCODER`.

## Goals

- Add `EffectKind::Robot`, appended at the end of `EffectKind::ALL` (index 13), label `ROBOT`, insert-only,
  with `resets_knobs: true` so picking it lands on its own launch positions.
- Reuse the existing `Vocoder` DSP through a thin `acid-core` `Robot` engine. No second filter bank, no
  duplicate band/envelope code. Fix the robot tuning in the core: 16 bands, fast attack (about 8 ms), crisp
  release (about 30 ms), and a sharper band Q (about 6) for the nasal, mechanical 70s character.
- Expose only `SOURCE` (`DEVICE` / `SAMPLE`, `SELF` is `DEVICE` with no key), `MIX`, `SHIFT`, the `MOD` door
  and `ON`. `MIX` launches high (90%) and `SHIFT` centred; `SOURCE` launches at `DEVICE`, which with no key
  is audible self-vocoding on a held chord.
- The `SOURCE` and `MOD` tooltips carry the setup hint: for the best classic robot voice, load a dry spoken
  phrase through `SAMPLE` (or key a voice-like track on `DEVICE`), hold a chord on the carrier track, and use
  `SELF` only as the metallic fallback with nothing loaded.
- Document setup step by step in a new guide page, update the effect counts/lists/pins, and retake the
  effect picker picture plus add a robot-face picture.
- `SOURCE`, `MIX` and `SHIFT` are learnable through the existing `EffectKnob` targets (indices 0, 1, 2);
  `MOD` is a door like `SC`, not learnable.

## Non-goals

- No new DSP, band count, or vocoder parameter. The full `VOCODER` and its two-page face stay unchanged.
- No bundled speech sample. A player loads their own spoken phrase or keys another track.
- No new save field and no `SAVE_VERSION` bump: `Robot` is appended after all stored kinds and a robot
  slot shares the existing vocoder sample-name field and `<data>/vocoder` store.
- No new MIDI learn target or shipped template row; the existing generic effect-knob template covers
  `SOURCE`, `MIX`, `SHIFT`.
- No new device kind or routing rule beyond insert-only, like `PUMP` and `VOCODER`.

## Approaches considered

- **Separate `EffectKind::Robot` over the existing `Vocoder` (chosen).** Matches the `PUMP` precedent: a
  one-pick preset kind, launch positions that reset on pick, a compact face. Costs one catalogue entry and
  the written-out match arms the repo already requires for every kind.
- **A preset control on `VOCODER` instead.** Keeps one kind, but requires a preset knob, a saved preset state,
  and makes the already two-page face more complicated rather than simplified. Rejected.
- **A duplicate robot vocoder engine.** Would let the robot use different bands, but duplicates the filter
  bank and envelope followers and creates two sources of truth for vocoding. Rejected: wrap `Vocoder` with
  fixed constants instead.

## Design, as approved

- **Catalogue**: `EffectKind::ALL: [EffectKind; 14]`, `Robot` after `Vocoder`; `knobs: ["SOURCE", "MIX",
  "SHIFT", "", "", ""]`; `switches: [None, None]`; `launch: [0.0, 0.9, 0.5, 0.0, 0.0, 0.0]` (`SOURCE` at
  `Device`); `says` explains the simplified robot vocoder and the best source setup; `is_midi: false`,
  `resets_knobs: true`, `routable: false`; `play_routing()` is `Routing::Insert`.
- **Engine**: `acid_core::effects::robot::Robot` wrapping `crate::vocoder::Vocoder`. It reads knobs 0/1/2 as
  `SOURCE`/`MIX`/`SHIFT`, converts the fixed `ROBOT_ATTACK_MS`, `ROBOT_RELEASE_MS`, `ROBOT_Q` constants to
  the vocoder's log-spaced positions, and delegates `set_sample`, `process` (with `ctx.key`), `is_silent`
  and `clear`. It allocates nothing after `new`.
- **Mixer**: `Engine::Robot(Robot)` in every written-out match (`kind`, `is_delay`, `set`, `process`,
  `is_silent`, `clear`, `take_line`, `build_engine`, sample refresh). The sample refresh handles both
  `Engine::Vocoder` and `Engine::Robot` from the slot's existing `sample` handle.
- **Face**: `draw_robot_row` reuses the vocoder's `SOURCE` cycling key, `MOD` door and cell/dial pattern,
  showing `MIX` and `SHIFT` in the first two knob cells, the `SOURCE` key in `extras[0]`, `MOD` in
  `extras[1]`, no page key, `ON` in place. The learn overlay and row switch target mapping learn `SOURCE` as
  `EffectKnob` index 0, `MIX` as 1, `SHIFT` as 2; `MOD` opens the existing sample browser or sidechain card
  and the sample restoration in `main` already visits every slot regardless of kind.
- **Tooltips**: `RobotSource`, `RobotMix`, `RobotShift`, `RobotMod` entries in `ui/tips.rs`, with the setup
  hint on the source and door tips.
- **Guide**: new `docs/guide/src/34-the-robot-voice.md` (in `SUMMARY.md`; cross-referenced from
  `25-the-effects.md` and `33-the-vocoder.md`) with a step-by-step classic robot setup; update counts,
  kind lists, routing notes, `20-reference.md`, `24-the-mixer.md`, root `README.md`, and `check.sh` pins; add
  a robot-face screenshot and retake `effect-picker.png`, updating `docs/guide/src/img/README.md`.

## What is left to the builder

The exact fixed constants and conversion helper names, the `draw_robot_row` factoring/shared helpers inside
`ui/mixer_panel.rs`, test names, and screenshot capture commands are recorded in
`plans/phase 48/01-robot-voice.md`. No open player-facing decision remains.
