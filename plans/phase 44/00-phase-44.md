# Phase 44 — the vocoder

Phase 44 adds a vocoder to the effects rack: cross-synthesis, where a **carrier** (the device the effect is inserted
on) is split by a bank of band-pass filters and each band's level is driven by a **modulator**'s envelope in that same
band. The modulator is a per-slot source, built in three stages, in this order:

1. **Sample modulator.** A loaded sample (a voice or a beat), looped. Reuses the sampler's WAV load/resample seam.
2. **Device-sidechain modulator.** Another device's output, routed through the compressor's key/sidechain seam (phase 14).
3. **Self modulator.** The device's own output — cheap once (2) exists.

One round, one PR. The design and the plan are [`01-vocoder.md`](01-vocoder.md).

The vocoder is the first effect in the rack with a *second, band-analyzed* input: the compressor's key is a peak
detector, but a vocoder runs the modulator's signal through the same bank of filters it runs the carrier through. The
genuinely new DSP is that 16-band filter bank plus its envelope followers; everything around it — the slot shape, the
sidechain card, the sample loader — is reuse.

Take round 1's plan next.
