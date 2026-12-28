# Phase 60 — Effect-style LFO boxes and the RANDOM section

One round, one branch (`phase-60-lfo-random-sections`), one PR: make the shared LFO boxes read like the mixer's effect
rows (shape/dest keys left under the heading, `RATE`/`DEPTH`/`RETRIG` dials middle, `ON`/`OFF` switch right) with a real
saved LFO on/off state; and gather `REPEAT RANDOM`, `BARS`, the random button (renamed `NOW`), `DENSITY` and the scale
dial (CHOPPER `AMOUNT`) into a bordered `RANDOM` box in the performance band, one LFO-box width and two LFO-box heights
(312 × 112 design px). Performance band grows to 112 px to align the box's two rows; the knob band shrinks to 164 px so
the LFO/ADSR boxes fill their row exactly and tone dials keep their size.

- [`01-lfo-and-random-sections.md`](01-lfo-and-random-sections.md) — LFO on/off state/save v53, band geometry and the
  RANDOM box/NOW rename, the effect-style LFO boxes and ON/OFF key, guide/pins/screenshots, and the branch review.
- [`02-pattern-and-device-boxes.md`](02-pattern-and-device-boxes.md) — the follow-on three-box performance band (`DEVICE`
  under ADSR, `PATTERN` under LFO1, `RANDOM` under LFO2), the BARS-style transpose selector, guide/pins/screenshots and
  the branch review; the transport row and `DRUMS` are left untouched for now as recorded technical debt.
- The binding designs are `docs/superpowers/specs/2026-12-27-lfo-and-random-sections-design.md` and
  `docs/superpowers/specs/2026-12-28-pattern-and-device-boxes-design.md`.

**Open player ruling:** the new LFO `ON`/`OFF` key is a new face control, so before it is coded the executor asks
whether it should be MIDI-learnable (proposed: yes, `LfoControl::On` appended after `Retrig`, shipped templates
unchanged) or face-only like `QUALITY`. Task 3 records both paths.

`./docs/guide/check.sh` must pass and affected face/LFO screenshots are retaken before the PR.
