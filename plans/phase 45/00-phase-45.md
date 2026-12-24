# Phase 45 — sample preview

Phase 45 adds the one thing the sample doors lack: the ability to **hear a sample before choosing it**. Today the
vocoder's modulator picker and the sampler/polysampler's import both open the OS's own file dialog (`rfd`), which cannot
audition audio, so a player hunts by name. This phase replaces both doors with a shared in-app **sample browser** that
loops the selected file through the output, and adds the same audition to the sampler's imported patch library.

One round, one PR. The design and the plan are [`01-sample-preview.md`](01-sample-preview.md).
