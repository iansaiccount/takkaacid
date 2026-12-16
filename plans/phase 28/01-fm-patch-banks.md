# Phase 28 — FM patch bank dropdown and bundled factory banks

## What is wrong today

- The FM patch card shows one flat list: the 32 self-authored voices of the built-in bank, followed by every voice from
  every imported `.syx` bank. There is no bank chooser, and an imported bank's voices are indistinguishable from the
  self-authored ones.
- The built-in bank is called "factory" in the code, although the FM card will now carry the eight Yamaha DX7 factory
  ROM banks as well. That name stops meaning one thing.
- A saved FM device stores only the voice name and `ALGO`. Real DX7 banks repeat names across banks (`PIANO 1`,
  `E.PIANO 1`, `HARPSICH 1`, `MARIMBA`, `CLAV 1`, `PICCOLO`, `XYLOPHONE`, `SYN-LEAD 1`, `TAKE OFF`, `TRAIN`, `TIMPANI`,
  `TOY PIANO`, `TUB BELLS`, `WASP STING`, `WATER GDN`, and more), so the name alone cannot say which voice to load.
- The player wants the eight factory ROM banks available out of the box, with the website credited, while keeping the
  existing self-authored `TakkaAcid` bank first.

## Design

### Banks and provenance

The nine built-in banks are ordered:

| key | dropdown title |
| --- | --- |
| `takka` | `TakkaAcid` |
| `rom1a` | `Master (EU/JP)` |
| `rom1b` | `Keyboard & Plucked` |
| `rom2a` | `Orchestral & Percussive` |
| `rom2b` | `Synth, Complex & Effects` |
| `rom3a` | `Master (US)` |
| `rom3b` | `Keyboard & Plucked (2)` |
| `rom4a` | `Orchestral & Percussive (2)` |
| `rom4b` | `Synth, Complex & Effects (2)` |

The ROM codes (`ROM1A`, `ROM1B`, …) are not shown in the titles. The two Master banks keep the site's own region
qualifier so they remain distinguishable; the other three headings occur twice on the site, so the second occurrence
(`rom3b`, `rom4a`, `rom4b`) gets `(2)`. Imported user banks remain after the built-in ones, sorted by bank name, with
keys `user:<bank name>` and their stored bank name as the title.

- Copy the eight downloaded files byte-for-byte into `rust/crates/acid-app/fm_banks/rom1a.syx` … `rom4b.syx`. Each is
  a 4104-byte DX7 32-voice bank; the existing `acid_core::fm::sysex::parse_sysex` parses them. The pinned source files
  (all `https://yamahablackboxes.com/patches/dx7/factory/<name>.syx`) have these SHA-256 values:

  | file | SHA-256 |
  | --- | --- |
  | `rom1a.syx` | `91416e81d0fad931f6c7b5dc5bcfd7b7c48f5340b3753b7d3bf99f439fdd104d` |
  | `rom1b.syx` | `15c817360f56f7bd0e269575291cbfac91a45f0ee6125479abfdc4d69a560b4b` |
  | `rom2a.syx` | `5254f04b674aa872e8f09a8b5828cc5454f79495e4aa5bbba8a3cac3c606a699` |
  | `rom2b.syx` | `1efb00f24e28df03470ebca19cadd63cb98b5f099b5e7502dd6f232ddb23af54` |
  | `rom3a.syx` | `157b71a53a9881c8209bb5de57f6d9519d5f43cb7cae591c4606e7fb52ff9d86` |
  | `rom3b.syx` | `0f21e5f28f0b6c77ef5cef839bb244d8946b2ee2243e88e1ba19f46c4aa85e30` |
  | `rom4a.syx` | `b34f01b5ee8690e5b45351a960eed3dea2fdd72318b419303d23f07d5e411fda` |
  | `rom4b.syx` | `d4eae13570569e27894a21593a9c591a474a1b945c13c3a0a933c42dee684c0b` |
- Record the source URL, the CC0 1.0 Universal statement, each file's SHA-256, displayed heading and voice count in
  `rust/crates/acid-app/fm_banks/CREDITS.md`. Credit **Yamaha Black Boxes** and
  <https://yamahablackboxes.com/collection/yamaha-dx7-synthesizer/patches/> there, in `README.md`, and in the guide.
- The eight files are parsed once behind a `OnceLock` in the app. `FmPatch::from_packed` turns each `PackedVoice` into
  the same compiled `FmPatch` type the TakkaAcid bank uses; no audio-core change is needed.
- Keep the existing self-authored recipes and their algorithms untouched. Rename the confusing TakkaAcid accessors
  from `factory_*` to `takka_*` so "factory banks" means the eight bundled Yamaha ROM banks, while a new `fm_banks`
  module owns the combined bank catalogue and resolution.

### Bank identity and the saved file

- Add `FmVoice { bank: String, name: String }` in `fm_banks.rs`; `TakkaAcid` uses bank key `takka`.
- `SavedFm` appends `bank: String` after `algo`, defaulting to `takka` for a file written before version 29. Bump
  `SAVE_VERSION` from 28 to 29. Keep `patch: Option<String>` and `algo: u8` in place; the old prefix stays readable.
- An old v28/v27 document with an imported voice and no `bank` resolves through a `takka`-bank fallback by searching
  imported banks for the saved voice name, preserving the pre-v29 behaviour. New saves write the resolved `bank` key.
- Resolution is bank-qualified: a voice name resolves only inside its named bank (and a missing/unknown bank or voice
  falls back to `TakkaAcid`'s `FM INIT` with the existing notice). A `user:` bank never collides with a built-in key.
- `SharedState` keeps both the pending choice (`want_fm_patch: Mutex<Option<FmVoice>>`) and the published identity
  (`fm_voice: Mutex<Option<FmVoice>>`), so two banks sharing a voice name cannot skip a reload just because the two
  names match. The saved-`ALGO` override marker (`fm_algo_saved`) and its phase-27 semantics stay unchanged.
- Selecting a voice from the card sends `Request::SetFmPatch(FmVoice)`; `main` resolves it against the built-in and
  imported banks, publishes the patch and identity, and sets `ALGO` to that voice's stored algorithm (the existing
  behaviour when a player picks a voice). Loading a saved document still preserves its saved `ALGO` override.

### The card

The existing `FM PATCH` card keeps its fixed rect, paging, wheel scrolling and `PREV` / `NEXT` / `PAGE n / m` /
`CLOSE` footer. The top title row becomes:

```
FM PATCH      [ BANK: TakkaAcid v ]      [ IMPORT SYSEX ]
[ voice row 1 ... ]
...
[ PREV ] [ NEXT ]   PAGE 1 / 3   [ CLOSE ]
```

- The bank selector is a dropdown button with the current bank title fitted into the remaining title-row width. A click
  opens an overlaid menu listing all banks in order (`TakkaAcid`, the eight ROM banks, then imported banks), with the
  current bank lit. Clicking a row selects that bank, keeps the card open, resets the voice list to page 1 and closes
  the menu; clicking outside or on the selector again closes the menu without changing the bank. The menu is drawn
  with egui shapes and `text::fit`, no font glyphs; it uses stable egui ids (`fm-bank`, `fm-bank-<key>`, `fm-bank-menu`)
  and uses the card's modal shield/layer rules so rows underneath do not receive the click.
- Opening the card selects the bank of the currently playing voice (or `TakkaAcid` when none is resolved yet); closing
  or re-opening the card resets the menu closed and the scroll to the current voice's bank page. Changing bank resets
  scroll to zero.
- The voice list contains only the selected bank's voices. `IMPORT SYSEX` stays a card action in the title row, above
  the voice list, so it is available for every bank; a newly imported bank appears in the dropdown under its own key
  and title. Importing still runs the existing `rfd` dialog in `main` and writes the existing `fm/*.json` bank file.
- Add one tooltip catalogue entry for the bank selector (`Control::FmBank`) with the nine-bank explanation and update
  `Control::FmPatch` / `Control::FmImportSysex` wording and the exhaustive `tips` match tests.

### Docs and credit

- `README.md`: the FM section names the nine banks (with `TakkaAcid` first), links Yamaha Black Boxes, and the licence
  section records the eight banks as CC0 1.0 Universal with a pointer to `fm_banks/CREDITS.md`.
- `docs/guide/src/28-the-fm-machine.md`: rewrite the patch-card section around the bank dropdown, list the headings and
  explain that `IMPORT SYSEX` adds user banks after the nine built-ins; credit Yamaha Black Boxes and link it. Update
  the save-version sentence from 28 to 29 and mention the saved bank identity.
- `docs/guide/src/20-reference.md`: describe the bank selector, the bank headings, `IMPORT SYSEX` and the new tooltip.
- `docs/guide/check.sh`: pin `TakkaAcid`, `Master (EU/JP)`, `Keyboard & Plucked (2)`, `Yamaha Black Boxes` and `CC0` so the book cannot lose
  the new credit or headings.
- Add a new `docs/guide/src/img/fm-card.png` showing the FM card with the bank dropdown open on a fresh first-run FM
  device, and add its row to `docs/guide/src/img/README.md` with the exact state and command. Existing `fm-face.png`
  is unchanged because the face itself does not change.

## Files

- Create: `rust/crates/acid-app/fm_banks/rom1a.syx`, `rom1b.syx`, `rom2a.syx`, `rom2b.syx`, `rom3a.syx`, `rom3b.syx`,
  `rom4a.syx`, `rom4b.syx`; `rust/crates/acid-app/fm_banks/CREDITS.md`; `rust/crates/acid-app/src/fm_banks.rs`;
  `docs/guide/src/img/fm-card.png`.
- Modify: `rust/crates/acid-app/src/fm_patches.rs` (TakkaAcid rename only; recipes unchanged),
  `rust/crates/acid-app/src/ui/fm_panel.rs`, `rust/crates/acid-app/src/ui/mod.rs`,
  `rust/crates/acid-app/src/ui/tips.rs`, `rust/crates/acid-app/src/state.rs`,
  `rust/crates/acid-app/src/persist.rs`, `rust/crates/acid-app/src/device.rs`, `rust/crates/acid-app/src/main.rs`,
  `rust/crates/acid-app/src/audio/renderer.rs`, `rust/crates/acid-app/src/lib.rs`, `rust/crates/acid-app/tests/fm_live.rs`,
  `rust/crates/acid-app/tests/fm_patches.rs`, `rust/crates/acid-app/tests/fm_levels.rs`,
  `rust/crates/acid-app/tests/persist.rs`, `README.md`, `docs/guide/src/20-reference.md`,
  `docs/guide/src/28-the-fm-machine.md`, `docs/guide/check.sh`, `docs/guide/src/img/README.md`.
- Test: add `rust/crates/acid-app/tests/fm_banks.rs` for the bank catalogue/identity; extend `fm_live.rs` for the card
  dropdown; update `persist.rs` migration/version fixtures and `fm_patches.rs` for the TakkaAcid rename.

## Interfaces

- `fm_patches.rs`:
  - `pub const TAKKA_COUNT: usize = 32;`
  - `pub fn takka_names() -> Vec<&'static str>`
  - `pub fn takka_voice(name: &str) -> Option<FmPatch>`
  - `pub fn takka_first_name() -> &'static str`
  - `pub fn takka_first() -> Arc<FmPatch>`
- `fm_banks.rs`:
  - `pub const TAKKA_BANK: &str = "takka";`
  - `pub const TAKKA_TITLE: &str = "TakkaAcid";`
  - `#[derive(Clone, Debug, PartialEq, Eq)] pub struct FmVoice { pub bank: String, pub name: String }`
  - `#[derive(Clone, Debug, PartialEq, Eq)] pub struct FmBank { pub key: String, pub title: String, pub voices: Vec<String> }`
  - `pub fn banks(imported: &[SavedFmBank]) -> Vec<FmBank>` — TakkaAcid, the eight built-in ROM banks, then imported
    banks in `list_fm_banks` order.
  - `pub fn resolve(want: Option<&FmVoice>, imported: &[SavedFmBank]) -> (FmVoice, Arc<FmPatch>)` — returns the
    normalized bank/voice identity and compiled patch, falling back to TakkaAcid `FM INIT`; legacy `takka` requests
    whose name is not a Takka voice search imported banks by name.
  - `pub fn has_voice(voice: &FmVoice, imported: &[SavedFmBank]) -> bool` and
    `pub fn missing_notice_with(want: &FmVoice, imported: &[SavedFmBank]) -> Option<String>`.
  - `pub fn fill_if_silent_with(state: &SharedState, imported: &[SavedFmBank]) -> bool` — same role as today, comparing
    the resolved `FmVoice` identity and preserving the saved-`ALGO` marker.
- `state.rs`: `fm_voice() -> Option<FmVoice>`, `want_fm_patch() -> Option<FmVoice>`,
  `set_want_fm_patch(Option<FmVoice>)`, `set_fm_patch(Arc<FmPatch>, FmVoice)` (or an equivalent pair that cannot drift);
  keep `fm_algo()`, `set_fm_algo()`, `mark_fm_algo_saved()`, `take_fm_algo_saved()` unchanged.
- `persist.rs`: `SavedFm { patch, algo, bank }` with `bank` defaulted to `takka`; `SAVE_VERSION = 29`; `apply_fm` and
  `saved_fm` convert between `SavedFm` and `FmVoice`.
- `device.rs`: `Request::SetFmPatch(FmVoice)`; update every match arm.
- `ui/mod.rs`: `PanelState` holds `fm_banks: Vec<FmBank>` (fed from `main`, never reads disk), `fm_card_bank: String`
  and `fm_bank_open: bool`.
- `ui/fm_panel.rs`: `CardAnswer { Play(FmVoice), ImportSysex }`; public geometry helpers for tests
  `bank_rect(area, s)`, `import_rect(area, s)`, `bank_menu_rect(area, s)` and `bank_option_rect(menu, s, row)`.
- `ui/tips.rs`: `Control::FmBank` added to the catalogue with all exhaustive matches updated.
- CLI/file contract: the eight `.syx` files stay exactly as downloaded; `fm_banks/CREDITS.md` records their SHA-256
  and CC0 1.0 status.

## Tests

- `tests/fm_banks.rs`:
  - `the_nine_builtin_banks_are_in_order_and_the_eight_rom_banks_parse` — exact keys/titles, 32 voices per ROM bank,
    trimmed ASCII names; TakkaAcid has the original 32 names and `FM INIT` first.
  - `duplicate_voice_names_resolve_inside_their_own_bank` — e.g. `PIANO 1` in `rom1a` and `rom3a` produce their own
    bank's patch, not the first match; `resolve` returns the bank-qualified `FmVoice`.
  - `imported_banks_follow_the_builtins_and_use_user_keys` — an imported `MY BANK` appears after `rom4b` with key
    `user:MY BANK`; a bank named `rom1a` cannot collide with the built-in key.
  - `unknown_bank_or_voice_falls_back_to_takka_fm_init_with_a_notice`; legacy `takka` request for an imported voice is
    found by name for v28 compatibility.
  - `filling_a_device_compares_bank_identity_and_preserves_a_saved_algo` — same voice name in two banks reloads; saved
    `ALGO` marker not consumed by wrong/missing choices unexpectedly.
  - `takka_algorithms_are_unchanged` — hash/equality of the self-authored `VoiceSpec` algorithms against the existing
    table, so the algorithm-curation round starts from the same voices.
- `tests/persist.rs`:
  - update `SAVE_VERSION` pin and fixtures to 29; `a_version_28_document_gives_an_fm_device_the_takka_bank` (missing
    `bank` defaults to `takka`); `an_fm_bank_voice_and_algo_override_round_trip`; duplicate-name banks survive save/load;
    old v28 imported voice resolves by name.
  - existing phase-27 saved-`ALGO` tests keep their assertions with `FmVoice`/`SavedFm` updated.
- `tests/fm_live.rs`:
  - opening the card paints `FM PATCH`, the bank selector with `TakkaAcid`, `IMPORT SYSEX`, and only TakkaAcid voices;
  - opening the dropdown paints all nine titles in order and the selected bank lit; choosing `Orchestral & Percussive` keeps the card open, shows its 32 voices, resets scrolling, and clicking a voice emits
    `Request::SetFmPatch(FmVoice { bank: "rom2a", name })`;
  - choosing the `Master (EU/JP)` (`rom1a`) and `Master (US)` (`rom3a`) banks and picking duplicate `PIANO 1` sends different bank keys;
  - wheel/page controls page the selected bank's 32 voices; choosing a bank from page 3 returns to page 1;
  - clicking outside the menu closes it without changing the voice; `IMPORT SYSEX` remains clickable from every bank.
- `tests/tips_live.rs`/`ui/tips.rs`: `Control::FmBank` title/description is present, `FM PATCH` description names the
  bank dropdown, and the bank selector answers the hover tooltip.
- `docs/guide/check.sh`: pins the new bank titles and credit; new `fm-card.png` row and image exist.
- Gates: workspace tests, clippy `-D warnings`, fmt check, guide check.

## Tasks

- [x] **Task 1: Bundle the eight CC0 ROM banks and credit them.**
  - Copy the eight `.syx` files into `rust/crates/acid-app/fm_banks/`; create `CREDITS.md` with source URL, CC0 1.0
    statement, displayed headings, voice count and SHA-256 for each file.
  - Add `tests/fm_banks.rs` skeleton/parse test (or start it in Task 2) verifying 32 voices per file; make `README.md`
    and guide credit edits in Task 5, or record them here if the plan is executed task by task.
  - Commit: `feat(fm): bundle the eight CC0 DX7 factory banks`.
- [x] **Task 2: Split TakkaAcid from the bank catalogue.**
  - Rename `fm_patches` Takka accessors to `takka_*`; create `fm_banks.rs` with `FmVoice`, `FmBank`, embedded `OnceLock`
    parser, `banks`, `resolve`, `has_voice`, `missing_notice_with`; add `pub mod fm_banks`.
  - Add `tests/fm_banks.rs` cases for order, parse, duplicate-name resolution, imports and legacy lookup; update
    `tests/fm_levels.rs`/`tests/fm_patches.rs` imports.
  - Commit: `refactor(fm): separate TakkaAcid from the FM bank catalogue`.
- [x] **Task 3: Add bank identity to FM state and save version 29.**
  - Add `FmVoice` to `SharedState` pending/current identity, thread `Request::SetFmPatch(FmVoice)` through `main`, add
    `SavedFm.bank` with default `takka`, bump `SAVE_VERSION` to 29, update `apply_fm`/`saved_fm` and the renderer fallback.
  - Extend `tests/persist.rs` and `tests/fm_banks.rs` for v28 migration, bank-qualified round trips and saved `ALGO`.
  - Commit: `feat(persist): save the FM bank identity at version 29`.
- [x] **Task 4: Build the FM card bank dropdown.**
  - Add `fm_banks`/`fm_card_bank`/`fm_bank_open` to `PanelState`, populate from `main`, draw the title-row bank selector,
    `IMPORT SYSEX` action and overlaid menu; scope voice rows to the selected bank; update `Control::FmBank`/tips.
  - Add `tests/fm_live.rs` card/dropdown/paging/selection tests.
  - Commit: `feat(fm): add the bank dropdown to the FM patch card`.
- [x] **Task 5: Update the book, screenshot and credit.**
  - Update `README.md`, guide pages 20/28, `check.sh` pins and `img/README.md`; take `fm-card.png` with the dropdown open
    on a fresh first-run FM session (check display and window size first).
  - Run `./docs/guide/check.sh`.
  - Commit: `docs(fm): document the bank dropdown and credit Yamaha Black Boxes`.
- [x] **Task 6: Gates and review.**
  - Run `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`, and the
    guide check; dispatch a fresh reviewer on the branch diff against the base; fix findings in this branch.
  - Commit/record results in `## Progress`.

## Non-goals

- No algorithm curation or worksheet changes; TakkaAcid's stored `ALGO` recipes stay exactly as they are.
- No VRC or GreyMatter banks; only the eight Factory ROM banks from the linked page.
- No editing, copying or exporting of bank voices; the bundled banks are read-only choices.
- No audio-engine changes, no new DSP code, no change to user `.syx` file format.
- No removal of `IMPORT SYSEX`; player-imported banks stay supported and appear after the nine built-ins.

## Progress

- **Tasks 1–5 complete; Task 6 pending review.** The eight `.syx` files are bundled under
  `rust/crates/acid-app/fm_banks/` with SHA-256 values and the CC0 1.0 Universal statement in `CREDITS.md`.
  `fm_patches` is now the self-authored `TakkaAcid` bank; `fm_banks` owns the nine-bank catalogue, bank-qualified
  `FmVoice`, legacy imported-name lookup, fallback notices and resolution. `SavedFm` appends `bank` at save version 29;
  v28 files open as `takka`; `SharedState` stores pending and published identity; `Request::SetFmPatch` carries the bank
  and voice. The FM card has the `BANK:` selector, overlaid menu (covering the voice list), bank-scoped voice rows,
  `IMPORT SYSEX` in the title row and focus/tooltip support. `tests/fm_banks.rs` covers the nine titles, 32 voices per
  ROM bank, duplicate-name resolution, imported-bank keys, legacy lookup, identity reloads and preserved saved `ALGO`;
  `tests/fm_live.rs` covers dropdown order, selecting banks/voices, duplicate names, page reset, outside click, import
  availability, opening-bank selection and imported banks. README, guide 20/28, `check.sh` pins, `img/README.md` and
  the new `fm-card.png` are updated. Workspace gates and `docs/guide/check.sh` are green.
- **Review (fresh whole-branch subagent) findings and fixes:**
  - Stale guide sentence "Save version 28..." removed; `docs/guide/check.sh` now has `gone 'Save version 28'`.
  - Bank menu now pages with `fm_bank_scroll`, `bank_menu_rows`/`prev`/`next` geometry and wheel scrolling (reusing `page_count`/`page_of`/`page_start`/`turn_page`/`page_readout`), so imported banks past the first menu page stay reachable; tested with nine imported banks. The menu slab covers the whole voice list while open; the plan's `fm-bank-menu` interaction id is present.
  - Per-frame disk read/allocation fixed: `fill_if_silent_with` no longer stores `want_fm_patch` when it was `None`; `main` only reads `fm/` when `fm_refresh` or an FM device's pending want differs from its published `fm_voice`; built-in/parsed names are cached, and `find_identity`/`has_voice`/`missing_notice_with` match packed names without compiling a patch (`is_takka` now used too); `missing_notice_with` runs only while a want is still unresolved. `patching` tests pin default fill leaving `want` empty.
  - The old dial-series algorithm test was replaced with one explicit 32-entry `(name, algorithm)` table; duplicate test removed.
  - Added persist tests for duplicate `PIANO   1` across `rom1a`/`rom3a` round-trips and for a v28 imported voice resolving through `Rack::from_saved` with a saved `ALGO`; FM live tests now cover page 3→choose bank reset and paging a ROM bank, imported banks beyond the menu page, import from all nine banks, and title-row/menu geometry at 0.65×/1×/1.6×. Card title-row geometry now uses `sampler_panel`'s exported card padding/row/title constants.
  - Opening the card no longer resets an imported bank key while `fm_banks` is still empty awaiting the frame's refresh; README's `fm-card.png` wording matches the menu slab. The credit test and the eight-file SHA-256 copy script pass; full gates re-run after these fixes.
- **Second review:** clean with P2 notes; acted on the untested empty-list imported-bank guard (live test added), `README` wording (footer at card's foot), bank-menu paging docs (guide 28/20), wheel + `PREV` tests, selected-bank page on menu open, and `SetFmPatch` keeping the requested pending voice so a vanished bank raises the fallback notice. Remaining notes (duplicate bank-list read on the open frame, steady-state tiny `FmVoice` clones) are accepted as UI-thread-only and recorded here.
