# TX81Z bundled banks

The four bundled TX81Z banks besides the self-authored `TakkaTX81Z` (in `tx81z_patches.rs`) are the
Yamaha TX81Z factory preset banks A–D. Their provenance:

## Yamaha TX81Z Factory A–D (`tx81z-factory-a.syx` … `tx81z-factory-d.syx`)

- **What they are:** the Yamaha TX81Z factory preset banks A through D — all 32 voices each, 128 voices in total:
  - **A (`tx81z-factory-a.syx`):** `GrandPiano` through `Squeezebox`.
  - **B (`tx81z-factory-b.syx`):** `Trumpet81Z` through `BreathOrgn`.
  - **C (`tx81z-factory-c.syx`):** `NylonGuit` through `DigiAnnie`.
  - **D (`tx81z-factory-d.syx`):** `BaadBreath` through `Efem Toms`.

  Each is in the 32-voice VMEM bank format. Unlike the Juno-106 patch dump, the TX81Z VMEM voice carries its
  10-character name inline, so no `.names` sidecar is needed.
- **Source:** downloaded from sysexdb.com as `1758.syx`–`1761.syx`, the factory banks A, B, C and D respectively.
- **License:** these are Yamaha's factory presets (© Yamaha), not CC0 or public-domain. Unlike the CC0-dedicated
  DX7 banks in `fm_banks/`, these banks have no redistribution grant; they are bundled at the project owner's
  direction as a documented exception to the TX81Z's standing "self-authored only" rule. sysexdb.com is the
  download source, not the rights holder.
