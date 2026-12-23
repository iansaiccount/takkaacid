# TX81Z bundled banks

The one bundled TX81Z bank besides the self-authored `TakkaTX81Z` (in `tx81z_patches.rs`) is the
factory bank below. Its provenance:

## Yamaha TX81Z Factory D (`tx81z-factory-d.syx`)

- **What it is:** the Yamaha TX81Z factory preset bank D — all 32 voices (`BaadBreath` through
  `Efem Toms`) in the 32-voice VMEM bank format. Unlike the Juno-106 patch dump, the TX81Z VMEM
  voice carries its 10-character name inline, so no `.names` sidecar is needed.
- **Source:** downloaded from sysexdb.com as `1761.syx`, the factory bank D dump.
- **License:** these are Yamaha's factory presets (© Yamaha), not CC0 or public-domain. Unlike the
  CC0-dedicated DX7 banks in `fm_banks/`, this bank has no redistribution grant; it is bundled at
  the project owner's direction as a documented exception to the TX81Z's standing "self-authored
  only" rule. sysexdb.com is the download source, not the rights holder.
