# Phase 40 — the ADSR amp envelope

The sampler, polyphonic sampler and FM machine get a per-machine ADSR amp envelope on a new knob row under the
tone row. The acid and drum faces stay untouched.

- [`01-amp-envelope.md`](01-amp-envelope.md) — **the round.** Four learnable controls (`ATTACK`, `DECAY`, `SUSTAIN`,
  `RELEASE`) on `SAMPLER`, `POLYSAMPLER` and `FM`; a neutral FM launch that leaves the DX7 operator envelopes in charge
  until a knob moves; legacy sampler migration; `SAVE_VERSION` 39.
- [`02-face-groups.md`](02-face-groups.md) — **the face polish.** Bordered `ADSR`, `LFO1` and `LFO2` groups, 42 px
  dials across ADSR/LFO/performance, `LFO1`/`LFO2` on the left with the patch select at the far right, `SHUFFLE` in the
  old `RANDOM` slot and `RANDOM`/density/scale at the right.
- [`03-fm-release-and-compact-keys.md`](03-fm-release-and-compact-keys.md) — **the follow-up.** FM active-VCA `RELEASE`
  now holds the DX7 source for the chosen fade, rectangular keys are the transport row's 44 px height, and the `AUTO`
  border/legend is removed.

**State:** 01 in flight; 02 and 03 implemented and awaiting player review before screenshots.
