# Phase 43 — more classic synths, one shared patch loader

Phase 43 adds more classic synth emulators to the rack, each with the patch loader the FM machine already has — a `BANK:`
dropdown over a catalogue of banks, a paged list of voices, and `IMPORT SYSEX` — and makes that loader **shared**, so each
new synth brings its own banks but reuses one card. One phase, three rounds, one PR per round.

The research that chose the synths is
[`.superpowers/phase-43-synth-research.md`](../.superpowers/phase-43-synth-research.md) (a read-only research brief, not a
design). The one decision that shapes everything else: **the DX7's CC0 bank situation does not generalize.** Only the
Yamaha 6-op FM family has clearly redistributable banks. Every non-FM classic synth has "free to download" banks with no
license, so its *bundled* factory content must be a self-authored bank (the same move the project already made with
`TakkaAcid`), while community banks remain loadable through `IMPORT SYSEX` — the player imports them, we never bundle them.

Rounds, in order:

1. **The shared loader + DX7II banks.** Extract the FM card's bank-browser chrome into a shared module, and prove it with a
   second bank *source* for the existing FM device: twelve VRC cartridge banks. Ground truth showed these "DX7II" banks are
   standard DX7-format 4104-byte banks (no 155-byte parser needed), bundled under the same CC0 assertion as the eight ROMs.
   The plan is [`01-shared-patch-loader-and-dx7ii.md`](01-shared-patch-loader-and-dx7ii.md). No new device kind, no new
   engine, no `SAVE_VERSION` move — DX7II is banks, not a machine.
2. **Juno-106 (subtractive analog).** A new `DeviceKind` and a new engine — DCO (saw/pulse/PWM/sub/noise) → cascaded-OTA
   24 dB filter → VCA → ADSR, plus chorus and LFO — reusing the acid voice's oscillator/filter/VCA/envelope scaffolding.
   Documented single-patch SysEx; a self-authored starter bank (no CC0 exists for Juno). Fills the warm-analog
   pads/techno slot. Its own plan follows when round 1 lands.
3. **TX81Z (4-op FM).** A new `DeviceKind`; the existing 6-op FM machine generalized to 4 operators, 8 algorithms and 8
   selectable waveforms per operator (the waveform tables are the only genuinely new DSP). Documented VCED/ACED/PCED
   SysEx; a self-authored starter bank. Fills the gritty-digital FM / `LatelyBass` techno slot. Its own plan follows.

The named candidates that did **not** survive research, and why: **Access Virus** (format is community reverse-engineered,
GPL-adjacent tooling we must not absorb, and a huge 3-osc VA engine), **Yamaha CS-series** (the CS-80 has no MIDI patch
memory — there is no patch format to browse), and **Prophet-5** (documented format but copyrighted factory banks and
undocumented rev4 reserved bytes — a viable later pick, behind Juno for the subtractive slot).

Take round 1's plan next.
