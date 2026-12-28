# Rename JUNO to JUNIOR and TX81Z to TEXZY

## Intent

Remove the Roland and Yamaha brand names from the application: the two synth kinds, their faces, pickers,
tooltips, presets, source files, modules, types, functions, tests and guide pages become **JUNIOR** and **TEXZY**.
The machines remain inspired by the sounds of the Roland Juno-106 and Yamaha TX81Z, and remain compatible with
those devices' SysEx banks; that compatibility and inspiration stay documented in the guide.

`FM` is already the DX7-style machine's non-brand name and is unchanged.

## Decisions and non-goals

- **Names:** `JUNO` → `JUNIOR`, `TX81Z` → `TEXZY` everywhere in product UI and docs other than compatibility prose.
  Rust identifiers map `Juno` → `Junior`, `Tx81z` → `Texzy`, `juno` → `junior`, `tx81z` → `texzy`, and
  `TX81Z_*` → `TEXZY_*`. Source and test files follow (`juno_*` → `junior_*`, `tx81z_*` → `texzy_*`,
  `acid-core::juno` → `acid-core::junior`, `acid-core::tx81z` → `acid-core::texzy`).
- **Import boundary exception:** the original-device SysEx import API keeps its names and compatibility paths:
  `persist::import_juno_sysex`, `persist::import_tx81z_sysex`, `JunoImportError`, `Tx81zImportError`,
  `SavedJunoBank`, `SavedTx81zBank`, `juno_banks_dir`, `tx81z_banks_dir`, `unique_juno_bank_name`,
  `unique_tx81z_bank_name`, the `Device::Request::ImportJunoSysex` / `ImportTx81zSysex` variants,
  `acid_core::junior::ImportedJunoVoices`, `acid_core::texzy::ImportedTx81zVoices`, and the user import folders
  `<data>/juno` and `<data>/tx81z`. Existing imported banks keep loading.
- **Bundled factory data:** bundled original-device `.syx` files keep their source names (`juno-106-factory.syx`,
  `tx81z-factory-*.syx`) and `CREDITS.md` provenance; their parent folders rename to `junior_banks/` and
  `texzy_banks/`.
- **Saved format:** the device kind strings become `JUNIOR` and `TEXZY`, and the saved device halves become
  `junior` / `texzy` with the new starter bank keys and `JUNIOR INIT` / `TEXZY INIT` defaults. `SAVE_VERSION`
  moves from 55 to 56. Per the phase 61 save-cleanup ruling there are no legacy field or kind aliases: an older
  document still opens safely, with unknown fields ignored and unknown kinds using the existing default fallback.
- **Guide:** page files rename to `31-the-junior.md` and `32-the-texzy.md`, image files to `junior-face.png` and
  `texzy-face.png`, and `SUMMARY.md`/cross-references follow. Each page states the original-device inspiration
  and SysEx compatibility, naming the original device only in that compatibility paragraph. Current guide pages,
  `check.sh` pins and picture metadata use the new names. Historical plan/spec records and old picture-session
  notes are not rewritten except where they name an image file that moved.
- **Screenshots:** retake the pictures whose visible content changes (`juno-face.png` → `junior-face.png`,
  `tx81z-face.png` → `texzy-face.png`, and any picture showing the device picker, bank titles, strip names or
  mapping card with the renamed labels), update `img/README.md` rows and add the phase-62 session line.
- **No brand names elsewhere:** no new architecture, no sound changes, no new controls. `FM` is untouched.

## Verification

- Workspace gates: nextest, clippy `-D warnings`, fmt check; guide check.
- Tests updated for the new names plus assertions that the original-device SysEx parsers and import functions
  still accept the bundled/imported banks and that the renamed kinds, bank titles and defaults appear in the UI
  and saved format (`SAVE_VERSION = 56`).
- Fresh read-only strong-tier branch review before the PR.
