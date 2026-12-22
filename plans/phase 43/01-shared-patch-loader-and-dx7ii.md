# Round 1 — the shared patch loader + DX7II

The first of phase 43's three rounds: extract the FM card's bank-browser chrome into a shared, synth-agnostic module,
then prove it carries a second bank *source* — the Yamaha DX7II's 155-byte voice format, parsed onto the existing 6-op
engine, with its VRC cartridge banks bundled.

## Intent, and why

The FM patch card (`ui/fm_panel.rs::patch_card`) is the loader the player wants every new synth to have: a `BANK:` dropdown
over a catalogue of banks, a paged list of voice names, `IMPORT SYSEX`, and `PREV`/`NEXT` paging. Today that card is
FM-shaped end to end — it reads `FmBank`, returns `FmVoice`, and owns its geometry inline. Round 2 (Juno) and round 3
(TX81Z) will each need the same card over their own banks, so the card must be shared *now*, before the first new device
kind exists, or it gets copied twice (the second-list trap the maintainability rules exist to prevent).

DX7II is the proof that the shared loader carries a second source without a second device kind. It is the same 6-op FM
architecture — no new engine, no new face, no `SAVE_VERSION` move — only a different SysEx voice format. Parsing it onto the
existing `FmPatch` is a "free win" that both exercises the shared loader and gives the existing `FM` device a larger,
license-settled bank pool.

## Goals

- Extract the FM card's chrome — bank selector + dropdown menu, paged voice list, import key, `PREV`/`NEXT`/`CLOSE`, page
  readout, wheel scroll, shield and close — into a shared `ui::patch_card` module with no FM types in it, so Juno and TX81Z
  reuse it verbatim.
- A small leaf data module (`patch::{PatchBank, PatchAnswer}`) both the browser and the per-synth catalogues name, so no
  module depends on `ui` just to name a bank.
- A DX7II SysEx parser in `acid-core::fm` that reads the DX7II voice and bank formats and maps each voice onto the existing
  `FmPatch` (the DX7-compatible subset: six operators, algorithm, feedback, LFO, pitch envelope), dropping DX7II-only
  parameters — fractional output level, pan, unison, microtuning, and the extra envelope break points. No engine change.
- Bundle the DX7II VRC cartridge banks as built-in banks beside the eight DX7 ROMs, with their provenance and hashes in
  `fm_banks/CREDITS.md`, **only if** their CC0 status is confirmed; otherwise ship the parser + import and bundle nothing.
- The existing `FM` face, card behaviour, save format and every other machine bit-for-bit unchanged.

## Non-goals

- No new `DeviceKind` this round — DX7II is banks, not a machine.
- No bit-accurate DX7II: microtuning, pan, unison, fractional output level and the extra envelope break points are not
  modelled; a DX7II voice plays through the existing engine with its DX7-compatible subset. This matches the FM machine's
  stated bar (MSFA-level DX7-voice compatibility, not hardware emulation).
- No new synthesis, no per-operator editor, no patch export, no MIDI dump/import over the port — the existing file-import
  seam only, widened to accept the DX7II format.
- No `SAVE_VERSION` bump: a DX7II bank is just another built-in bank key in the free-string `SavedFm.bank` field.
- No generalisation of the sampler's patch card (it is a different shape — factory/yours rows, `NEW FROM WAV`, pencil
  edit — and is not this round's concern).

## Anti-goals (what would make this wrong)

- Bundling any DX7II bank whose CC0 status is not confirmed — the project's standing anti-goal ("shipping any patch data
  that is not clearly cleared for this MIT workspace").
- A shared card that still names `fm_` types, so Juno's round would have to re-plumb it.
- A refactor that changes a rendered byte, a saved byte, or a live test, with a green suite (the phase-9 trap).
- A second geometry or a second paging implementation: the card's rects and paging must be the *only* copy, moved from
  `fm_panel`, not duplicated.
- An import seam that silently misparses a DX7II file as a DX7 file, or vice versa.

## Constraints and current shape

- `ui/fm_panel.rs::patch_card` (returning `CardAnswer::Play(FmVoice) | ImportSysex`) is the whole card; its geometry helpers
  (`bank_rect`, `import_rect`, `bank_menu_rect`, `bank_option_rect`, `bank_menu_rows`, `bank_menu_prev_rect`,
  `bank_menu_next_rect`) are `pub` and unit-tested there. The shared card primitives (`card_rect`, `card_rows`,
  `page_count`, `page_of`, `page_readout`, `page_start`, `turn_page`, `heading_cell`) already live in `ui/sampler_panel.rs`
  and `fm_panel` imports them.
- `PanelState` (in `ui/mod.rs`) holds seven FM card fields — `fm_card`, `fm_card_scroll`, `fm_banks`, `fm_card_bank`,
  `fm_bank_open`, `fm_bank_scroll`, `fm_refresh` — written by `fm_panel`, `ui/dispatch.rs` (one `fm_card` reset), and
  `main.rs` (the `fm_refresh`/`fm_banks` re-read loop at ~1614–1677).
- `fm_banks.rs` holds `FmBank { key, title, voices }` (already generic in shape), `BuiltInBank { key, title, bytes }` (8 DX7
  ROMs, each parsed with `sysex::parse_sysex`), `banks()` (TakkaAcid + 8 ROMs + imported), and `resolve`/`fill_if_silent_with`.
- `acid-core/src/fm/sysex.rs` parses DX7 single-voice (163-byte, format `0x00 0x01 0x1b`) and bank (4104-byte, format
  `0x09 0x20 0x00`) messages into `ImportedVoices { name, voices: Vec<PackedVoice> }`; `PackedVoice` is the 128-byte VMEM,
  `FmPatch::from_packed`/`to_packed` the codec. `persist::import_fm_sysex` and `list_fm_banks` feed `SavedFmBank { name,
  voices: Vec<PackedVoice> }`.
- `persist::SavedFm { patch: Option<String>, algo: u8, bank: String }` records the bank key as a free string; `SAVE_VERSION =
  40`.
- Tips are the catalogue `ui/tips.rs::Control` (currently `FmPatch`, `FmBank`, `FmImportSysex`, plus shared `CardPrev`,
  `CardNext`, `CardClose`).
- Gates: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`,
  `./docs/guide/check.sh`; live tests drive `draw_panel` through real egui frames (`tests/fm_live.rs`,
  `tests/fm_banks.rs`).

## Approaches considered

1. **Extract a shared card now, prove it with DX7II (chosen).** One generic browser, one leaf data module, DX7II as the
   second bank source. Smallest honest step; the refactor is the deliverable and DX7II is its acceptance test.
2. **Add DX7II first, refactor the card when Juno arrives.** Ships the banks sooner but leaves the card FM-shaped, so Juno's
   round pays the refactor plus a second plumb, and the risk that the two cards drift. Rejected: the refactor is this
   round's point.
3. **Make DX7II a new `DeviceKind`.** Faithful to "a synth per device", but it is the same engine and the same face — a new
   kind buys a new picker row and save plumbing for no new sound. Rejected.

## The design, as decided

### Task 1 — the shared card (pure refactor, no behaviour change)

- New leaf module `rust/crates/acid-app/src/patch.rs` (registered `pub mod patch;` in `lib.rs`):
  - `pub struct PatchBank { pub key: String, pub title: String, pub voices: Vec<String> }`
  - `pub enum PatchAnswer { Play { bank: String, name: String }, Import }`
  - No `egui`, no crate deps — the data model a synth's patch browser renders and answers with.
- New render module `rust/crates/acid-app/src/ui/patch_card.rs`:
  - `pub struct PatchCardState { pub open: bool, pub scroll: usize, pub bank_open: bool, pub bank_scroll: usize, pub bank:
    String, pub banks: Vec<PatchBank>, pub refresh: bool }`
  - `pub struct PatchTips { pub bank: tips::Control, pub voice: tips::Control, pub import: tips::Control }`
  - `pub fn patch_card(ui, state: &mut PatchCardState, title: &str, playing: Option<(&str, &str)>, tips: PatchTips, tooltips: bool, panel: Rect, s: f32) -> Option<PatchAnswer>`
    (`tooltips` added during Task 1: the card's hover help must still honour `PanelState::tooltips` without the shared
    module knowing `PanelState`).
  - The geometry helpers move here from `fm_panel` verbatim (`import_rect`, `bank_rect`, `bank_menu_rect`, `bank_option_rect`,
    `bank_menu_rows`, `bank_menu_prev_rect`, `bank_menu_next_rect`), importing the shared primitives from `sampler_panel` as
    `fm_panel` did. The unit test `the_bank_header_and_menu_fit_the_card_at_both_scale_ends` moves with them.
  - `patch_card` takes the per-synth tips in `PatchTips`, so the module names no FM tip and no FM type.
- `ui/fm_panel.rs` keeps `CardAnswer`, `patch_name`, `draw`, `draw_algo`, `draw_heading`, `algo_cell`, `ALGO_SELECTOR_ID`,
  `tone_knob_id` and the dial catalogue tests. Its `patch_card` shrinks to an adapter: build `Vec<PatchBank>` from
  `fm_banks::banks(imported)`, map the playing identity to `Option<(&str, &str)>`, call `patch_card::patch_card` with
  `title: "FM PATCH"` and `PatchTips { bank: FmBank, voice: FmPatch, import: FmImportSysex }`, then map
  `PatchAnswer::Play` back to `CardAnswer::Play(FmVoice)` and `Import` to `ImportSysex`. `ui/mod.rs`'s dispatch
  (the `match` on `fm_panel::CardAnswer`) is unchanged. The adapter owns the empty-list fallback (`fm_banks::banks(&[])`)
  and the vanished-bank reset to `TAKKA_BANK` (only when the list was non-empty), because a synth-agnostic card knows
  neither the fallback catalogue nor the default bank key; the shared card only selects `position(bank).unwrap_or(0)`.
- `PanelState`'s seven `fm_*` fields collapse into one `pub patch_card: patch_card::PatchCardState`. `fm_banks::banks()`
  returns `Vec<PatchBank>`; `FmBank` is deleted (it was already generic-shaped). Call sites rename:
  `ui/dispatch.rs` (`panel.fm_card` → `panel.patch_card.open`) and `main.rs` (`fm_refresh`/`fm_banks` → `patch_card.refresh`
  / `patch_card.banks`).
- No behaviour change: `tests/fm_banks.rs` and `tests/persist.rs` pass unchanged; the three card tests
  (`tests/fm_live.rs`, `tests/patch_paging_live.rs`, `tests/face_groups_live.rs`) pass with only mechanical path/field
  renames (assertions unchanged); `SAVE_VERSION` does not move; the guide does not move.

### Task 2 — the DX7II parser (acid-core)

- `acid-core/src/fm/sysex.rs` gains DX7II parsing, or a sibling module re-exported from `fm`. `parse_sysex` (the one the
  import seam already calls) auto-detects DX7 vs DX7II by the SysEx format bytes and dispatches; both return
  `ImportedVoices` so `persist::import_fm_sysex`, `list_fm_banks` and `SavedFmBank` need no change.
- The DX7II voice maps onto the existing `FmPatch`: six operators' rates/levels (reduced from the DX7II envelope to the DX7
  4-rate/4-level shape by the rule the fetched spec implies, pinned by a test), algorithm, feedback, LFO, pitch envelope,
  name. DX7II-only fields are dropped. A DX7II voice compiles to a `PackedVoice`, so it stores and resolves exactly like a
  DX7 voice.
- The first step is to fetch and record the DX7II voice and bank SysEx byte layouts (Yamaha's published format; the research
  brief links the manual), and pin the byte offsets as test constants before writing the parser — never guess a format.

### Task 3 — bundle the DX7II banks + catalogue + book

- `fm_banks.rs::BuiltInBank` gains a format discriminator (DX7 vs DX7II); `built_in()` dispatches the parser per entry. The
  DX7II VRC banks become more `BuiltInBank` rows (keyed `dx7ii-…`) so they appear in the existing `banks()` list after the
  eight ROMs.
- Download the VRC bank `.syx` files from yamahablackboxes, record their SHA-256 and CC0 provenance in
  `fm_banks/CREDITS.md` (matching the existing DX7 table), and `include_bytes!` them. **License gate:** confirm the DX7II
  banks carry the same CC0 dedication the DX7 banks did — read `fm_banks/CREDITS.md` and the site page; if the CC0 status is
  not confirmable, bundle nothing and record the decision in `## Progress` (parser + import still ship).
- `fm_banks.rs`'s module doc ("eight built-in ROM banks") and `ui/tips.rs`'s `FmBank`/`FmImportSysex` copy update to the new
  bank count and mention the DX7II banks.
- The guide (`docs/guide/src/28-the-fm-machine.md`): the "nine built-in banks" list and the CC0 sentence extend to the DX7II
  banks; `docs/guide/check.sh` gains a pinned fact (the DX7II banks are named and their CC0 provenance stated) and a `gone`
  guard where a number changes. `fm_banks/CREDITS.md` is the provenance the page cites.

## What is left to the builder

The exact DX7II envelope→DX7 4/4 reduction rule (from the fetched spec, pinned by test); whether DX7II parsing is a sibling
module or inline in `sysex.rs`; the exact bank keys and titles for the bundled VRC banks; the precise `gone` guard wording in
`check.sh`.

## Review focus

- Plain `Tab`/`Shift+Tab` untouched; the shared card carries **no** `fm_` type, and `fm_panel::patch_card` is a thin adapter
  (a reviewer reading it should see the adapter, not a second browser).
- `tests/fm_banks.rs` and `tests/persist.rs` pass with **no edits**, and the three card tests (`fm_live.rs`,
  `patch_paging_live.rs`, `face_groups_live.rs`) pass with only mechanical path/field renames (assertions unchanged) —
  the refactor's proof; any other edit there is a finding.
- A DX7II `.syx` parses to 32 voices; a DX7 `.syx` still parses as before (the auto-detect never crosses the two).
- The DX7II bank files in `fm_banks/` have SHA-256 rows and a stated CC0 provenance; if the license gate failed, no `.syx`
  file exists in the tree and `## Progress` says why.
- `SAVE_VERSION` is still 40 and `tests/persist.rs` pins the same bytes.

## Tasks

- [x] **Task 1: the shared card** — extract `patch::{PatchBank, PatchAnswer}` and `ui::patch_card`, collapse `PanelState`'s
  `fm_*` fields, adapt `fm_panel::patch_card`; gates green; `fm_banks`/`persist` untouched and the card tests only
  mechanically renamed.
- [x] **Task 2+3 (re-shaped): the twelve DX7II VRC banks** — ground truth showed the VRC banks are standard DX7-format
  4104-byte banks, so no parser and no `BuiltInBank` format discriminator were needed; bundle the twelve banks + CREDITS
  (CC0 assertion, same as the eight ROMs), guide + `check.sh`; gates green.

## Progress

- **Task 1 — done (2026-12-22).** Added leaf `patch::{PatchBank, PatchAnswer}` and shared `ui::patch_card`
  (`PatchCardState`, `PatchTips`, `patch_card`, and the seven geometry helpers plus their unit test); collapsed
  `PanelState`'s seven `fm_*` fields into `patch_card::PatchCardState`; deleted `FmBank`; `fm_banks::banks()` now returns
  `Vec<PatchBank>`; `fm_panel::patch_card` is a thin adapter with `CardAnswer` and the `ui/mod.rs` dispatch unchanged. Two
  plan gaps recorded and resolved with the supervisor during the task: a `tooltips: bool` parameter on the shared
  `patch_card` (help-off must still hide tips), and adapter-owned fallback/reset (the shared card knows neither FM's
  fallback bank list nor its default key). The shared card's own `egui::Id` strings are de-FM'd to `patch-*`/`patch-bank-*` so the module names no synth (they are click ids, not drag ids, and no test pins them); the FM panel's own ids (`fm-patch-heading`, `fm-patch-tip`, `fm-knob`, `fm-algo`) stay.
  The `tests/fm_live.rs` "no edits" expectation contradicted collapsing the fields it observes, so the three card tests
  (`fm_live.rs`, `patch_paging_live.rs`, `face_groups_live.rs`) got only mechanical field/path renames with every assertion
  unchanged; `tests/fm_banks.rs` and `tests/persist.rs` are untouched. Proof: `cargo test --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all green; `SAVE_VERSION` still 40.

- **Tasks 2 + 3 — done (2026-12-22), re-shaped with the player's sign-off.** Fetching ground truth for the "DX7II
  parser" collapsed it: the twelve VRC "DX7II" banks on yamahablackboxes are **standard DX7-format 4104-byte banks**
  (header `F0 43 00 09 20 00`, valid checksums), not the DX7II's 155-byte voice format. There was no parser to write. The
  player approved re-shaping "DX7II" into **twelve more DX7-format factory banks**, bundled under the same CC0 assertion
  the eight ROMs already carry (the site states no license; the CREDITS claim is the project's own, consistent with
  precedent). Added `vrc1001..1003` × A/B × 1-32/33-64 as `BuiltInBank` rows (keys `vrc1a`…`vrc3b2`), 12 `.syx` files in
  `fm_banks/`, CREDITS table with SHA-256 + provenance and the "DX7-format, not 155-byte" note, the guide's bank list and
  CC0 sentence, `tips` copy, and `check.sh` (pinned `VRC`/`Decay A 1-32`/`Percussion B 33-64`/`twenty-one built-in banks`,
  `gone` guard for the old "nine"). `tests/fm_banks.rs` count/CREDITS assertions and two `fm_live` dropdown tests updated
  to page the now-21-bank menu. All four gates green (`cargo test --workspace`, clippy `-D warnings`, `fmt --check`,
  `./docs/guide/check.sh`); `SAVE_VERSION` still 40.

- **Rename (2026-12-22) — the VRC banks named by instrument.** The player asked that the twelve banks be named for what is
  in them, not the site's `Decay`/`Sustain`/`Percussion A/B 1-32` labels. Renamed from the actual voice lists on the
  yamahablackboxes page: `vrc1a` `Pianos & Mallets`, `vrc1a2` `Guitars & Basses`, `vrc1b` `Plucked & Bells`, `vrc1b2`
  `Harps & Chimes`, `vrc2a` `Brass & Strings`, `vrc2a2` `Brass & Woodwinds`, `vrc2b` `Flutes & Leads`, `vrc2b2` `Strings &
  Orchestra`, `vrc3a` `Drums & Percussion`, `vrc3a2` `Cymbals & Gongs`, `vrc3b` `Taiko & Effects`, `vrc3b2` `Sound Effects`.
  Bank keys are unchanged (they are save-file identifiers, not display names). Titles updated in `fm_banks.rs`, the
  `EXPECTED_KEYS_TITLES` test, `CREDITS.md`'s table, the guide's bank list and `check.sh` pins (`Pianos & Mallets` /
  `Sound Effects`); `fm-card.png` retaken so the screenshot shows the named banks. Gates green.
