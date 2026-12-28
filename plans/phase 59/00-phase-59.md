# Phase 59 — `HI-Q`/`LIVE` `STRETCH` quality for the pitched sample players

One round, one branch (`phase-59-sample-player-quality`, stacked on `phase-58-chopper-stretch-quality`), one stacked
PR: give `SAMPLER`, `POLYSAMPLER` and `RE-PLAYER` the `HI-Q`/`LIVE` quality option that CHOPPER got in phase 58, using
a live pure-Rust spectral Signalsmith port (`audio-stretch`, MIT) behind the existing `LiveStretch` seam. `LIVE` (WSOLA)
stays the default so existing sessions and the current sound do not change; `HI-Q` is opt-in. The guide must say that
the main benefit is for strings and pads, and that `HI-Q` can have a performance hit (more CPU per voice; the spectral
workspace is reserved per sample-player voice even while `LIVE` plays).

- [`01-sample-player-stretch-quality.md`](01-sample-player-stretch-quality.md) — the spectral engine behind the seam,
  voice/machine selection, state/save v52/shared quality catalogue/renderer wiring, the three face `QUALITY` keys and
  tips, the guide/pins/screenshots, and the branch review.
- The binding design is `docs/superpowers/specs/2026-12-27-sample-player-stretch-quality-design.md`.
- CHOPPER and DRUMS are untouched; FM/JUNO/TX81Z/ACID have no `STRETCH`.

The player checks `HI-Q` vs `LIVE` by ear (strings/pads and a short one-shot) once the keys are live; the guide is part
of the round and `./docs/guide/check.sh` must pass before the stacked PR.
