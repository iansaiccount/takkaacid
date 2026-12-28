# Juno-106 bundled banks

The one bundled Juno bank besides the self-authored `TakkaJunior` (in `junior_patches.rs`) is the
factory bank below. Its provenance:

## Juno-106 Factory (`juno-106-factory.syx` + `juno-106-factory.names`)

- **What it is:** the Roland Juno-106 factory preset bank — all 128 presets (`Accordion` through
  `Xylophone`).
- **Source:** downloaded as a Java-librarian `.106` library from
  <https://www.presetpatch.com/f/roland-juno-106/juno-106-factory_106> and converted to Juno-106
  single-patch SysEx by this project. The `.106` file is a Java-serialized `Library` of `Patch`
  objects; a throwaway converter extracted each patch's name and 18-byte parameter array, which
  were re-encoded as 24-byte `F0 41 30 0n pp … F7` messages. `juno-106-factory.names` is the
  per-voice name list (the Juno-106 patch dump carries no names).
- **License:** these are Roland's factory presets (© Roland), not CC0 or public-domain. Unlike the
  CC0-dedicated DX7 banks in `fm_banks/`, this bank has no redistribution grant; it is bundled at
  the project owner's direction as a documented exception to the Juno's standing "self-authored
  only" rule. presetpatch.com is the download source, not the rights holder.
