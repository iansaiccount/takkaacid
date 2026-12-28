# Plan 01 — Rename JUNO to JUNIOR and TX81Z to TEXZY

**Goal:** remove the brand names `JUNO` and `TX81Z` from the app's names and code, renaming the kinds, faces,
files, modules, types, functions, tests and current guide, while retaining SysEx-compatibility import names/paths
and documenting the original-device inspiration.

**Design:** [`docs/superpowers/specs/2026-12-29-rename-junior-texzy-design.md`](../../docs/superpowers/specs/2026-12-29-rename-junior-texzy-design.md).

**Non-goals:** no sound/DSP changes, no new controls, no `FM` rename, no rewrite of historical plans/specs, no
legacy save aliases (phase 61's no-backwards-compat ruling).

## Tasks

### Task 1 — Core and app rename

**Files:** `rust/crates/acid-core/src/juno/**` → `junior/**`, `src/tx81z/**` → `texzy/**`, core tests, and
`rust/crates/acid-app/src/**`, `tests/**`, `Cargo` module declarations.

- Rename `acid_core::juno` → `acid_core::junior` and `acid_core::tx81z` → `acid_core::texzy`; rename all
  Juno/Tx81z types/constants/functions/modules and their files (`JunoPatch`/`JuniorPatch`, `Tx81zPatch`/`TexzyPatch`,
  `JunoMachine`/`JuniorMachine`, `Tx81zMachine`/`TexzyMachine`, `JunoChorus`, `JunoKnob`, `JunoVoice`, etc.).
- Rename `acid-app` source modules/files (`juno_banks.rs`, `juno_knobs.rs`, `juno_patches.rs`, `ui/juno_panel.rs`
  and TX81Z twins) and tests (`tests/juno_*` → `tests/junior_*`, `tests/tx81z_*` → `tests/texzy_*`, core test
  files similarly), plus the bundled bank data folders (`juno_banks/` → `junior_banks/`,
  `tx81z_banks/` → `texzy_banks/`) while keeping the original-device `.syx` filenames and credits.
- Keep the explicit import boundary names/paths from the design: `import_juno_sysex`, `import_tx81z_sysex`,
  `JunoImportError`, `Tx81zImportError`, `SavedJunoBank`, `SavedTx81zBank`, `juno_banks_dir`, `tx81z_banks_dir`,
  `unique_juno_bank_name`, `unique_tx81z_bank_name`, `Request::ImportJunoSysex`/`ImportTx81zSysex`,
  `ImportedJunoVoices`/`ImportedTx81zVoices`, and `<data>/juno`/`<data>/tx81z` import folders.
- Rename UI captions and strings: `JUNO`→`JUNIOR`, `TX81Z`→`TEXZY`, `TakkaJuno`→`TakkaJunior`,
  `TakkaTX81Z`→`TakkaTexzy`, `JUNO INIT`→`JUNIOR INIT`, `TX81Z INIT`→`TEXZY INIT`, tooltips/titles and
  `juno-wave` id/const names. Keep compatibility prose in tooltips naming Juno-106/TX81Z where it describes
  imported SysEx.
- Rename saved format: `SavedJuno`→`SavedJunior`, `SavedTx81z`→`SavedTexzy`, `SavedDevice` field names
  `juno`/`tx81z`→`junior`/`texzy`, bank keys `"junior"`/`"texzy"`, kind captions `JUNIOR`/`TEXZY`, and bump
  `SAVE_VERSION` from 55 to 56 with its doc comment. Update persist byte/field/round-trip pins.
- Update all unit/live tests, import tests, MIDI templates/learn labels/metrics and `tests/common` helpers.
- Run gates from `rust/`: `cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo fmt --check`.

### Task 2 — Guide, compatibility docs, pins and screenshots

**Files:** `docs/guide/src/**`, `docs/guide/check.sh`, `docs/guide/src/img/**`, plans phase 62 progress.

- Rename guide pages `31-the-juno-106.md` → `31-the-junior.md`, `32-the-tx81z.md` → `32-the-texzy.md`; update
  `SUMMARY.md`, all cross-page links and references; rename image files `juno-face.png` → `junior-face.png`,
  `tx81z-face.png` → `texzy-face.png` and update every reference.
- Rewrite current guide prose, labels, example names and pins to `JUNIOR`/`TEXZY`; keep original brand names
  only in explicit compatibility/inspiration sentences (e.g. "inspired by the sound of the Roland Juno-106",
  "compatible with Juno-106 SysEx banks", "inspired by the Yamaha TX81Z", "compatible with TX81Z VCED/ACED/VMEM
  SysEx banks"). Update guide fact pins and gone guards.
- Retake all screenshots whose visible text changes (at least `junior-face.png`, `texzy-face.png`, `picker.png`,
  and any bank/strip/mapping pictures showing the old names) using the documented fresh-Xvfb recipe; update
  `docs/guide/src/img/README.md` rows and add the phase-62 session line; kill every app/Xvfb started.
- Run `./docs/guide/check.sh` from the repo root and re-run workspace gates if any Rust changed.

### Task 3 — Review, fixes and pull request

**Files:** any file findings require; plan progress.

- Dispatch a fresh read-only strong-tier reviewer with the plan's Files/Interfaces/design and the branch diff
  against `main`; no Critical/Important findings may remain.
- Apply findings, record dispositions in `## Progress`, run all gates, push the branch and open a PR against
  `main` (never push to `main`).

## Progress

- **Planning** — done: scope and import-boundary ruling recorded in the design doc and this plan; branch
  `phase-62-rename-junior-texzy` created from merged `origin/main` (`ddb8f5f`, PR #110).
- **Task 1 (Core and app rename)** — done: `acid_core::juno` → `acid_core::junior` and `acid_core::tx81z` →
  `acid_core::texzy` with all Juno/Tx81z types, constants, functions, modules and tests renamed (`JUNIOR`/`TEXZY`
  captions, `TakkaJunior`/`TakkaTexzy`, `JUNIOR INIT`/`TEXZY INIT`; `DeviceKind::Junior`/`Texzy`), app modules/files
  (`junior_banks.rs`, `junior_knobs.rs`, `junior_patches.rs`, `ui/junior_panel.rs` and TEXZY twins), integration tests
  (`tests/junior_*`, `tests/texzy_*`, core `tests/junior_*`) and bundled bank folders (`juno_banks/` → `junior_banks/`,
  `tx81z_banks/` → `texzy_banks/`). Import boundary kept as designed: `import_juno_sysex`/`import_tx81z_sysex`,
  `JunoImportError`/`Tx81zImportError`, `SavedJunoBank`/`SavedTx81zBank`, `juno_banks_dir`/`tx81z_banks_dir`,
  `unique_juno_bank_name`/`unique_tx81z_bank_name`, `ImportJunoSysex`/`ImportTx81zSysex`,
  `ImportedJunoVoices`/`ImportedTx81zVoices`, `<data>/juno` and `<data>/tx81z` folders, and the original-device `.syx`
  filenames and CREDITS provenance (originals named only in compatibility/provenance prose). Saved format renamed to
  `SavedJunior`/`SavedTexzy`, `SavedDevice` fields `junior`/`texzy`, bank keys/defaults `junior`/`texzy`, kind captions
  `JUNIOR`/`TEXZY`, and `SAVE_VERSION` 55 → 56 with its doc comment; no legacy aliases. All unit/live/persist/MIDI/
  import tests updated, with SAVE_VERSION pins at 56. Gates: `cargo nextest run --workspace` (2880 passed, 1 skipped),
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green. Commit `2e01a95` (81 files).
- **Task 2 (Guide, compatibility docs, pins and screenshots)** — done: guide pages renamed
  `31-the-juno-106.md` → `31-the-junior.md` and `32-the-tx81z.md` → `32-the-texzy.md`, images renamed
  `juno-face.png` → `junior-face.png` and `tx81z-face.png` → `texzy-face.png` (old pixels carried until the screenshot
  worker retakes them), `SUMMARY.md`, cross-page links and image references updated, and current `img/README.md` rows
  updated (historical picture-session notes keep their wording except the renamed image filenames). Current guide prose,
  labels, bank names, init voice names and examples rewritten to `JUNIOR`/`TEXZY`; original-device inspiration and SysEx
  compatibility stated on the JUNIOR page (Roland Juno-106; single-patch/librarian banks via `IMPORT SYSEX`) and the
  TEXZY page (Yamaha TX81Z; VCED/ACED/VMEM, factory banks A–D and user imports). `docs/guide/check.sh` pins and gone
  guards updated for the new names plus stale `JUNO`/`TX81Z` captions, links and image filenames; `./docs/guide/check.sh`
  green. Commit `a7f81e2`. Screenshot half done: inspected the current pictures and retook the three whose pixels
  still showed retired captions — `picker.png`, `junior-face.png` and `texzy-face.png` — on fresh `Xvfb` displays
  `:331`/`:332`/`:333` (`getdisplaygeometry` `2000 1400`, window `1960x1340`, `WINIT_X11_SCALE_FACTOR=2` software GL,
  pointer parked at 1990,1390) with fresh empty `/tmp/takka-guide-62-*` data dirs, `+` at 1898,104 and picker rows
  `980,712` (`JUNIOR`) / `980,760` (`TEXZY`), ten seconds for the add-notice to clear. `img/README.md` current rows
  and a phase-62 picture-session line were updated; the cards/strip/mapping/mixer pictures were checked and carry no
  retired captions. `./docs/guide/check.sh` green. Commit `cb1695c`; every debug app and `Xvfb` killed by exact PID,
  no processes left.
- **Task 3 (Review, fixes and PR)** — done: fresh read-only strong-tier reviewer read the full branch diff against `main` before fixes: **OK with notes** (no Critical, 1 Important, 4 Minor). Findings and dispositions (commit `3a0c825`):
  - **Important 1 (player-visible `Junior` casing in prose/notices)** — fixed: `ui/tips.rs` bodies now say `JUNIOR's` / `The JUNIOR patch` / `JUNIOR card`; `junior_banks::missing_notice_with` says `JUNIOR voice …`; `main` import notice says `imported N JUNIOR voices`; `tests/junior_banks.rs` asserts the notice names `JUNIOR`.
  - **Minor 2 (over-eager comment renames of original-device/spec references)** — fixed: restored `tx81z.csd` in `texzy/wave.rs`, TX81Z firmware references in `texzy/mod.rs` and `texzy/patch.rs`, and `receiving Juno-106`/`Juno librarian` in `junior/sysex.rs`.
  - **Minor 3 (guide repeats original-device names outside the first compatibility paragraph)** — ruled allowed as compatibility/provenance prose per plan Task 2's wording ("explicit compatibility/inspiration sentences"); no guide change.
  - **Minor 4 (no explicit pre-56 open-safety/no-alias test)** — fixed: added `a_pre_rename_document_opens_safely_without_legacy_aliases` in `tests/persist.rs` (version-55 document with `JUNO`/`juno` and `TX81Z`/`tx81z` opens, sanitizes to the default `ACID` machine, and ignores the old halves) and added `"juno":`/`"tx81z":` to `the_current_file_writes_no_legacy_fields`.
  - **Minor 5 (file-dialog filter labels `Juno-106 SysEx`/`TX81Z SysEx`)** — ruled allowed compatibility/import text matching the tooltip prose and import boundary; no code change.
  Gates after fixes: `cargo nextest run --workspace` (2881 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, `./docs/guide/check.sh` (`guide: ok`) all green. PR: https://github.com/iansaiccount/takkaacid/pull/111.
