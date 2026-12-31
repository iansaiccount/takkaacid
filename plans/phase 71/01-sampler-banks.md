# Sampler Banks and CC0 Library Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> AGENTS.md says one task per fresh subagent; the parent is the orchestrator. Update this plan's `## Progress` at the end
> of every task.

**Goal:** Put the sampler and polyphonic sampler patch browser on the shared bank card and add six 16-patch CC0 sampler
banks over an expanded, normalised and credited sample pool.

**Architecture:** `sampler_banks` becomes the single bank catalogue (`BANKS`: `TakkaSampler` plus six bank modules),
while `sampler_patches` owns the pool/spec types and searches all banks. The shared `ui::patch_card` gains optional
extras (editable rows/pencil, audition toggle/hover output, wider import key) so the sampler keeps its audition, own-patch
pencil and `NEW PATCH FROM A SAMPLE` door without a second card. `kits/refresh.py` grows CC0 source adapters, a
`pitched` pool flag, root probing and generated `CREDITS.md`; each bank task adds its samples, sixteen patch specs and
tests.

**Tech Stack:** Rust workspace (`acid-app`), egui/eframe live panel tests, Python 3 stdlib + ffmpeg/curl in
`kits/refresh.py`, mdBook guide, Xvfb/xdotool/ImageMagick for the guide screenshot.

**Spec:** [`docs/superpowers/specs/2026-12-31-sampler-banks-design.md`](../../docs/superpowers/specs/2026-12-31-sampler-banks-design.md)

## Global Constraints

- Save contract unchanged: `SAVE_VERSION` and `SavedState`/`SavedDevice` fields do not change; a sampler patch is still
  identified by its single name string. Factory patch names are globally unique uppercase ASCII letters and spaces only
  (no digits, punctuation or glyphs).
- The existing sixteen patches keep their names, order, roots, zones and launch tones; `SAMPLER INIT` stays first in
  `TakkaSampler` and stays a fresh device's default. `TAKKA_BANK`'s key is `"sampler"` (not `"takka"`).
- Six new factory banks, each exactly sixteen patches, keys/titles: `acoustic`/`Acoustic`, `electronic`/`Electronic`,
  `vocal`/`Vocal`, `orchestral`/`Orchestral`, `percussion`/`Percussion`, `crazy`/`Crazy`. User bank key is `"user"`,
  title `"Your Patches"`, listed only when the player has patches.
- Every factory patch remains a gapless partition of MIDI 0..=127 with roots inside zones and levels in `(0.0, 1.0]`.
  Every bundled recording is mono 48 kHz 16-bit WAV, CC0/public domain with explicit source wording, shaped and peak
  normalised to `0.89` by `kits/refresh.py`; the whole pool stays under 32 MiB and each recording is 0.1–3.0 s.
- `PoolEntry` gains `pitched: bool`; existing 29 are `true`. Unpitched one-shots are `false` with a nominal root at the
  key where they play at natural speed; periodicity checks skip them. `refresh.py` rows carry the same flag at the end
  of the tuple.
- Shared card: existing other-synth card geometry, ids and behaviour stay unchanged; sampler's `NEW PATCH FROM A SAMPLE`
  import width is about 176 design px vs the shared 108, and its existing `sampler-patch-audition` id stays. No font
  glyphs; no `_` arm on catalogue enums; one catalogue per fact; one test harness in `tests/common/mod.rs`.
- Gates after every code task: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo fmt --check`; docs task also runs `./docs/guide/check.sh` from the repo root. Run gates sequentially
  with one writer. Kill any app/Xvfb by exact PID; `pgrep -x takka-acid` must print nothing.
- Network during bank tasks uses only verified direct URLs from the design/research collections; no new paid, login,
  CC-BY or unclear-licence sources. Never add the Meta Oculus pack, Karoryfer Marie Ork, FreePats GPL/CC-BY repos or
  README-only drum-machines.

## Review Focus

- **Stale bank list on the first card frame:** opening the sampler card on a current `Acoustic`/user patch must not show
  FM or break voices, and must not reset the selected bank to `TakkaSampler` before `main` refreshes; `TAKKA_BANK` is
  `"sampler"` and the factory list contains every factory bank even when `banks(&[])` is called.
- **Pre-existing user patch name collision:** factory-first resolution is the documented ruling; a user folder whose
  name matches a new factory patch is shadowed and a saved song naming it resolves to the factory patch. No migration.
- **Audition cleanup on every close path:** `CLOSE`, outside click, Escape, row pick and picking the import door must
  stop the preview, clear hover/audition/cache and not leave a stale global preview or silent hover next frame.
- **Unpitched percussion and noise:** one-shots marked `pitched = false` must still decode, have a root inside their
  zone, and play at natural speed at their nominal root; looped entries still pass the zero-crossing seam test.
- **Pool size and sample roots:** every new recording is used by a zone, its pitched root passes periodicity at the
  shaped file, credits name its collection/URL/licence, and the total `kits/samples` bytes stay under 32 MiB.

---

### Task 1: Shared patch card extras for pencil, audition and import width

**Files:**
- Modify: `rust/crates/acid-app/src/patch.rs`
- Modify: `rust/crates/acid-app/src/ui/patch_card.rs`
- Modify: `rust/crates/acid-app/src/ui/transport.rs` (only if a helper is needed; no id/caption changes to existing keys)
- Test: `rust/crates/acid-app/src/ui/patch_card.rs` (inline unit/geometry tests; live tests follow in Task 3)

**Interfaces:**
- `patch::PatchAnswer` gains `Edit { bank: String, name: String }`.
- `ui::patch_card::PatchCardExtras<'a>`:
  ```rust
  #[derive(Default)]
  pub struct PatchCardExtras<'a> {
      pub editable: Option<&'a dyn Fn(&str, &str) -> bool>,
      pub audition: Option<&'a mut bool>,
      pub hover: Option<&'a mut Option<String>>,
      pub preview_tip: Option<tips::Control>,
      pub import_width: Option<f32>,
  }
  ```
- Keep the existing `pub fn patch_card(...) -> Option<PatchAnswer>` signature and have it forward to
  `pub fn patch_card_extras(ui, state, title, playing, tips, import_label, tooltips, panel, s, extras: PatchCardExtras<'_>) -> Option<PatchAnswer>` with default extras (so all other synth adapters stay unchanged).
- Expose geometry helpers:
  `pub fn import_rect_for(area: Rect, s: f32, width: f32) -> Rect` (design px width defaulting to
  `CARD_IMPORT_WIDTH` for `import_rect`), and
  `pub fn preview_rect(area: Rect, s: f32, import_width: f32) -> Rect` (a square key of height
  `CARD_HEADER_HEIGHT * s` left of the import key with a 6 px gap).
- Move `pencil_rect` and `paint_pencil` from `ui/sampler_panel.rs` into `ui/patch_card.rs` as `pub fn pencil_rect` and
  private `paint_pencil`; keep `pub use super::patch_card::pencil_rect;` in `sampler_panel` until Task 3 updates tests.
- Extras behaviour in `patch_card_extras`:
  - When `editable` returns true for `(state.bank, name)`, draw the pencil at `pencil_rect(row, s)`; clicking the pencil
    answers `PatchAnswer::Edit { bank, name }` and does not also answer `Play`; clicking elsewhere on the row still plays.
    Pencil interact id uses `patch-edit-{bank}-{name}`.
  - When `audition` is `Some`: draw the headphone key at `preview_rect(area, s, import_width)` with id
    `sampler-patch-audition`, toggle the boolean on click, apply `preview_tip` hover help and accent/hover ring, and
    reset `hover` to `None` at the start of each frame; set it to the row's name while the pointer is over any voice row.
  - Use `import_label` in the width-aware import key; existing cards keep `108.0` (no visual/click change).
  - `PatchAnswer::Edit` is returned only when `editable` says so.

- [ ] **Step 1: Add failing unit/geometry tests**

In `ui/patch_card.rs` tests add tests that fail before the change:
```rust
#[test]
fn the_sampler_extras_reserve_a_preview_key_left_of_a_wider_import_key() {
    let panel = Rect::from_min_size(egui::Pos2::ZERO, theme::DESIGN_SIZE);
    let s = 1.0;
    let area = card_rect(panel, s);
    let normal = import_rect(area, s);
    let wide = import_rect_for(area, s, 176.0);
    assert!(wide.width() > normal.width());
    assert!((wide.right() - normal.right()).abs() < 0.01, "right-aligned with the shared key");
    let preview = preview_rect(area, s, 176.0);
    assert!(!preview.intersects(wide), "preview does not overlap the import key");
    assert!((preview.right() - wide.left() + -6.0).abs() < 0.01, "6 px gap");
    assert!(preview.height() > 0.0);
}
```
Add a headless egui frame test that builds a `PatchCardState` with one bank `{key:"user",voices:["MY PATCH"]}`, sets
`bank="user"`, `open=true`, calls `patch_card_extras` with `editable=Some(&|bank,_| bank=="user")`, simulates a click
at `pencil_rect(rows.rows[0], s).center()` and asserts the answer is
`Some(PatchAnswer::Edit { bank: "user".into(), name: "MY PATCH".into() })`, and a second click at the row's left side
answers `Play`. Add the analogous click on a bank without editable returning no `Edit`. Keep the existing tests in this
module passing, updating calls that construct extras only where signatures changed.

- [ ] **Step 2: Run the new tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --lib ui::patch_card`
Expected: FAIL — `PatchCardExtras`, `patch_card_extras`, `import_rect_for`, `preview_rect` do not exist.

- [ ] **Step 3: Implement the extras**

Implement `PatchAnswer::Edit`, `PatchCardExtras`, `patch_card_extras`, width-aware geometry, optional pencil/audition/
hover handling, and move the pencil drawing helpers. Leave `patch_card`'s existing callers untouched via the default
forwarder. Use `transport::card_button` for the import key at the chosen width; do not rename any existing shared id.

- [ ] **Step 4: Run tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --lib ui::patch_card`, then
`cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: PASS.

- [ ] **Step 5: Update Progress and commit**

Add Task 1 to `## Progress`, then:
```bash
git add rust/crates/acid-app/src/patch.rs rust/crates/acid-app/src/ui/patch_card.rs rust/crates/acid-app/src/ui/sampler_panel.rs "plans/phase 71/01-sampler-banks.md"
git commit -m "feat(ui): shared patch card extras for sampler pencil and audition"
```

---

### Task 2: Bank catalogue with the current sixteen as TakkaSampler

**Files:**
- Create: `rust/crates/acid-app/src/sampler_banks.rs`
- Create: `rust/crates/acid-app/tests/sampler_banks.rs`
- Modify: `rust/crates/acid-app/src/lib.rs` (`pub mod sampler_banks;`)
- Modify: `rust/crates/acid-app/src/sampler_patches.rs` (rename `PATCHES` to `TAKKA_PATCHES`, search all banks)
- Modify: `rust/crates/acid-app/tests/sampler_patches.rs`
- Modify: `rust/crates/acid-app/tests/pitch.rs`
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs` (use bank catalogue for list for now; full card move is Task 3)

**Interfaces:**
- `sampler_banks`:
  ```rust
  pub struct SamplerBankSpec {
      pub key: &'static str,
      pub title: &'static str,
      pub patches: &'static [crate::sampler_patches::PatchSpec],
  }
  pub const TAKKA_BANK: &str = "sampler";
  pub const USER_BANK: &str = "user";
  pub const USER_TITLE: &str = "Your Patches";
  pub static BANKS: &[SamplerBankSpec] = &[
      SamplerBankSpec { key: TAKKA_BANK, title: "TakkaSampler", patches: &crate::sampler_patches::TAKKA_PATCHES },
      // later bank tasks append their bank specs here
  ];
  pub fn banks(user_patches: &[String]) -> Vec<crate::patch::PatchBank>;
  pub fn bank_of(name: &str) -> Option<&'static str>;
  pub fn all_patches() -> impl Iterator<Item = &'static crate::sampler_patches::PatchSpec>;
  ```
- `sampler_patches::TAKKA_PATCHES: [PatchSpec; 16]` is the existing sixteen in existing order; remove `PATCHES`.
  `named`, `launch`, `ships`, `zone_count`, `preview_sample`, `first_name`, `first_patch` all derive from
  `sampler_banks::all_patches()` or `TAKKA_PATCHES[0]`.
- `sampler_banks::banks(&[])` lists the factory banks in `BANKS` order; if `user_patches` is non-empty it appends
  `PatchBank { key: "user", title: "Your Patches", voices: user_patches.to_vec() }`. `bank_of` returns the key of the
  first bank whose patches contain `name`, or `None`.
- `tests/sampler_patches.rs` and `tests/pitch.rs` iterate `sampler_banks::BANKS`/`all_patches()` instead of `PATCHES`;
  keep `the_pool_fits_its_budget` at 32 MiB and all existing pitch/loop invariants. In `pitch.rs`, derive the rooted map
  from all zones, assert every pool entry is named by some zone, keep the pinned 29-entry pitch-class check, and for
  entries not in `PINNED` assert `root_of` sits within 50 cents of the zone root; skip roots whose `PoolEntry.pitched`
  is false (none yet in this task).

- [ ] **Step 1: Write the failing bank catalogue test**

Create `tests/sampler_banks.rs`:
```rust
use acid_app::sampler_banks::{BANKS, TAKKA_BANK, USER_BANK, all_patches, bank_of, banks};
use acid_app::sampler_patches;

#[test]
fn takka_sampler_is_first_and_holds_the_existing_sixteen() {
    let listed = banks(&[]);
    assert_eq!(listed[0].key, TAKKA_BANK);
    assert_eq!(listed[0].key, "sampler");
    assert_eq!(listed[0].title, "TakkaSampler");
    assert_eq!(listed[0].voices.len(), 16);
    assert_eq!(listed[0].voices[0], "SAMPLER INIT");
    assert_eq!(sampler_patches::first_name(), "SAMPLER INIT");
    let bank = &BANKS[0];
    assert_eq!(bank.key, TAKKA_BANK);
    assert_eq!(bank.patches.len(), 16);
    assert_eq!(all_patches().count(), 16);
    for patch in bank.patches {
        assert_eq!(bank_of(patch.name), Some(TAKKA_BANK));
        assert!(sampler_patches::ships(patch.name));
    }
}

#[test]
fn the_user_bank_is_listed_only_when_the_player_has_patches() {
    assert!(banks(&[]).iter().all(|bank| bank.key != USER_BANK));
    let listed = banks(&["MY PATCH".to_string()]);
    let user = listed.last().expect("user bank appended");
    assert_eq!(user.key, USER_BANK);
    assert_eq!(user.title, "Your Patches");
    assert_eq!(user.voices, vec!["MY PATCH".to_string()]);
}
```
- [ ] **Step 2: Run the test to verify it fails**

Run: `cd rust && cargo nextest run -p acid-app --test sampler_banks`
Expected: FAIL — `sampler_banks` module missing.

- [ ] **Step 3: Implement the catalogue and search all banks**

Add `sampler_banks.rs` and `lib.rs` module, rename `PATCHES` to `TAKKA_PATCHES` and make `sampler_patches` resolve
through `all_patches()`. Update `sampler_panel`'s temporary flat list to build from `all_patches()`. Update
`tests/sampler_patches.rs` and `tests/pitch.rs` to the new iteration while keeping the existing root/loop assertions.

- [ ] **Step 4: Run tests and gates**

Run: `cd rust && cargo nextest run -p acid-app --test sampler_banks --test sampler_patches --test pitch`, then
`cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: PASS.

- [ ] **Step 5: Update Progress and commit**

Record the collision ruling from the design here (factory-first precedence; no migration), then commit:
```bash
git add rust/crates/acid-app/src/lib.rs rust/crates/acid-app/src/sampler_banks.rs rust/crates/acid-app/src/sampler_patches.rs rust/crates/acid-app/src/ui/sampler_panel.rs rust/crates/acid-app/tests/sampler_banks.rs rust/crates/acid-app/tests/sampler_patches.rs rust/crates/acid-app/tests/pitch.rs "plans/phase 71/01-sampler-banks.md"
git commit -m "feat(sampler): add bank catalogue with current sixteen as TakkaSampler"
```

---

### Task 3: Move the sampler patch card onto the shared bank card

**Files:**
- Modify: `rust/crates/acid-app/src/ui/sampler_panel.rs`
- Modify: `rust/crates/acid-app/src/ui/mod.rs`
- Modify: `rust/crates/acid-app/src/ui/dispatch.rs`
- Modify: `rust/crates/acid-app/src/main.rs`
- Modify: `rust/crates/acid-app/src/ui/patch_card.rs` (update the inline geometry tests that assumed a separate sampler card)
- Test: `rust/crates/acid-app/tests/sampler_live.rs`, `poly_sampler_live.rs`, `patch_paging_live.rs`,
  `patch_filter_live.rs`, `face_groups_live.rs`, `device_box_live.rs`

**Interfaces:**
- `PanelState` removes `sampler_card` and `sampler_card_scroll`; keeps `sampler_preview`, `sampler_hover`,
  `sampler_audition`, `sampler_audition_cache`, and the cached `sampler_patches: Vec<String>` (Plus `sampler_refresh`
  as the trigger for `main` to re-list user patches). `patch_card` remains the one open card state.
  `a_card_is_up` no longer checks `sampler_card`.
- `sampler_panel::patch_card(ui, state, shared, panel, s) -> Option<CardAnswer>` for `Sampler`/`PolySampler` only:
  - if `!state.patch_card.open`, call `close_sampler_card()` once if sampler preview state is dirty and return `None`;
  - if `state.patch_card.banks.first().map(|b| b.key.as_str()) != Some(sampler_banks::TAKKA_BANK)`, install
    `state.patch_card.banks = sampler_banks::banks(&state.sampler_patches)` (the cached user list the heading also uses
    when opening the card); reset `state.patch_card.bank = TAKKA_BANK` only if the current bank key is absent and is
    not `USER_BANK`; never overwrite a just-chosen `USER_BANK` before `main`'s next refresh adds it;
  - current patch `patch_name(shared)`, bank = `sampler_banks::bank_of(&current)` or `USER_BANK`; playing tuple
    `(state.patch_card.bank.as_str(), current.as_str())`;
  - call `patch_card::patch_card_extras` with title `"PATCH"`, tips `PatchTips { bank: SamplerBank, voice: SamplerPatch,
    import: SamplerPatch }`, label `"NEW PATCH FROM A SAMPLE"`, tooltips, extras
    `{ editable: Some(&|bank, _| bank == USER_BANK), audition: Some(&mut state.sampler_preview), hover:
    Some(&mut state.sampler_hover), preview_tip: Some(tips::Control::SamplerAudition), import_width: Some(176.0) }`;
  - map `Play { name, .. }` -> `CardAnswer::Play(name)`, `Edit { name, .. }` -> `CardAnswer::Edit(name)`,
    `Import` -> `CardAnswer::NewFromWav`; when the card closes, clear preview/hover/audition/cache and
    `state.global.set_preview(None)`.
- `draw_heading` on sampler/poly sampler opens `state.patch_card.open_on(bank)` with the current patch's bank or
  `USER_BANK`, sets `state.patch_card.refresh = true`; `put_cards_away()` runs first as today.
- `ui/mod.rs`: call sampler card only when `matches!(state.showing_kind(), DeviceKind::Sampler |
  DeviceKind::PolySampler)`; remove `sampler_card` branches in `dispatch::escape` and route Escape through
  `patch_card.open`/`close_sampler_card`; `service_preview` runs while `patch_card.open && sampler_preview` and clears
  preview otherwise.
- `main.rs`: in `patch_card.refresh`, add a `DeviceKind::Sampler | DeviceKind::PolySampler` arm reading
  `list_all_patches(&persist::patches_dir())`, updating `panel.sampler_patches` and installing
  `sampler_banks::banks(&bus)`; remove Sampler/PolySampler from the FM arm. Keep `sampler_refresh` sites (import,
  rename, delete, save draft, card open) refreshing the cache and setting `patch_card.refresh = true` so the card
  updates.
- `tips::Control::SamplerPatch`/new bank tip: add `SamplerBank` if not already present so the bank selector has hover
  help (`"SAMPLER BANK"` title, text describing TakkaSampler, the six factory banks and Your Patches); update
  `SamplerPatch` text to say the card lists banks and the player's own patches.

- [ ] **Step 1: Update failing live tests to the shared card**

Update the existing sampler card tests:
- `tests/sampler_live.rs`: heading opens `panel.patch_card.open`; rows come from `patch_card::patch_card_rows(card_rect,
  s)` and the current bank's voices; the first row in `TakkaSampler` is `SAMPLER INIT` (not the import row); the import
  door is the title-row key at `patch_card::import_rect_for(card, s, 176.0)` and opens the sample browser; user patches
  live in the `Your Patches` bank (`panel.patch_card.bank = USER_BANK`) and carry a pencil at
  `patch_card::pencil_rect`; audition button is at `patch_card::preview_rect(card, s, 176.0)` using the same hover/
  preview assertions as before; card closure clears preview fields on CLOSE, Escape and outside click.
- `tests/patch_paging_live.rs`: sampler test uses `patch_card_rows`, opens `panel.patch_card.open = true`, pages
  through `TakkaSampler`'s 16 voices with `PREV`/`NEXT`.
- `tests/patch_filter_live.rs`: replace the old "sampler card keeps its own layout without a filter" test with one that
  opens the sampler shared card, types into the filter (e.g. `"MARIMBA"`), asserts only matching `TakkaSampler` voices
  remain and page 1/1, and clearing restores the list.
- `tests/poly_sampler_live.rs`, `tests/face_groups_live.rs`, `tests/device_box_live.rs`: assert `panel.patch_card.open`
  instead of `panel.sampler_card` for Sampler/PolySampler; PolySampler card paints `"PATCH"` and bank selector.
- `ui/patch_card.rs` inline tests: update `the_filter_row_sits_under_the_title_and_above_rows_and_menu` and the other old
  sampler-card geometry comparisons to use `patch_card_rows` for every card; add a scale test for the 176 px sampler
  import key and preview key at 0.65x/1.0x/1.6x.

Run: `cd rust && cargo nextest run -p acid-app --test sampler_live --test patch_paging_live --test patch_filter_live --test poly_sampler_live --test face_groups_live --test device_box_live`
Expected: FAIL before the implementation.

- [ ] **Step 2: Implement the sampler adapter, state cleanup and main refresh**

Implement the Interfaces above. Remove the old bespoke card rendering from `sampler_panel.rs` (keep `service_preview`,
audition helpers and edit card); keep `close_sampler_card` clearing preview fields without a `sampler_card` flag. Ensure
the import label fits the 176 px sampler key at 0.65x and 1.6x and the preview key stays inside the card.

- [ ] **Step 3: Run tests and gates**

Run the focused tests above, then `cd rust && cargo nextest run --workspace`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Expected: PASS.

- [ ] **Step 4: Update Progress and commit**

```bash
git add rust/crates/acid-app/src/ui/sampler_panel.rs rust/crates/acid-app/src/ui/mod.rs rust/crates/acid-app/src/ui/dispatch.rs rust/crates/acid-app/src/ui/patch_card.rs rust/crates/acid-app/src/main.rs rust/crates/acid-app/src/ui/tips.rs rust/crates/acid-app/tests/sampler_live.rs rust/crates/acid-app/tests/poly_sampler_live.rs rust/crates/acid-app/tests/patch_paging_live.rs rust/crates/acid-app/tests/patch_filter_live.rs rust/crates/acid-app/tests/face_groups_live.rs rust/crates/acid-app/tests/device_box_live.rs "plans/phase 71/01-sampler-banks.md"
git commit -m "feat(sampler): use shared bank patch card with audition and pencil"
```

---

### Task 4: Refresh pipeline and the Acoustic bank

**Files:**
- Modify: `rust/crates/acid-app/kits/refresh.py`
- Add: `rust/crates/acid-app/kits/samples/<new>.wav`, regenerate `rust/crates/acid-app/kits/CREDITS.md`
- Create: `rust/crates/acid-app/src/sampler_banks/acoustic.rs`
- Modify: `rust/crates/acid-app/src/sampler_banks.rs`
- Modify: `rust/crates/acid-app/src/sampler_patches.rs` (`POOL` entries + `pitched: bool`)
- Modify: `rust/crates/acid-app/tests/sampler_patches.rs`, `tests/pitch.rs`, `tests/sampler_banks.rs`
- Modify: `rust/crates/acid-app/tests/sampler_live.rs` (bank switching + sampling a new bank)

**Interfaces:**
- `PoolEntry` adds `pub pitched: bool`; every existing `POOL` entry is `pitched: true`. `refresh.py` POOL rows become
  `(name, source, path, root_hz, what, seconds, looped, pitched)` and the script unpacks/emits credits accordingly.
- `refresh.py` sources and licence wording:
  - `vcsl` `https://raw.githubusercontent.com/sgossner/vcsl/master/{path}` — `"CC0 (VCSL — Versilian Community Sample Library)"`
  - `vsco` `https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/{path}` — `"CC0 (VSCO-2-CE — Versilian Community Sample Library)"`
  - `sp` existing Sonic Pi — `"CC0 (Sonic Pi's sample set)"`
  - `meta` `https://raw.githubusercontent.com/facebookincubator/Meta-open-sound/main/systems/instruments/{path}` — `"CC0 (Meta Open Sound instruments)"`
  - `freepats` `https://raw.githubusercontent.com/freepats/{repo}/main/{path}` (table path is `repo/path`) —
    `"CC0 (FreePats)"`
  - `producerspace` `https://archive.org/download/producer-space-cc0-sample-library/Producer%20Space/{path}` —
    `"CC0 (Producer Space)"`
  - `karoryfer` `https://raw.githubusercontent.com/sfzinstruments/karoryfer.272-merry-orks/master/{path}` —
    `"CC0 (Karoryfer 272 Merry Orks)"`
  with `quote(path, safe="/")` on path components (spaces, `#`, `,`, parentheses). Add `COLLECTIONS` mapping each
  source to `(display name, url, licence wording quote)` and generate `kits/CREDITS.md` from it plus the pool manifest:
  every source's collection heading/quote/URL and one table row per recording (name, what, root note/Hz, looped/pitched,
  source URL, licence).
- Add `--probe SOURCE PATH`: fetch/cache the file, decode at 48 kHz, take the loudest 8192-sample window past 0.15 s,
  scan MIDI notes 24..=96 with the existing `periodicity` measure and print the top three `(note, hz, correlation)`
  candidates; `--pool-only` still refreshes only pool WAVs and the full CREDITS page; `--measure-only` writes nothing.
- `POOL` periodicity check becomes `if pitched and correlation < 0.30: raise SystemExit(...)`; credits/table include
  the pitched flag/row. Keep shaping/peak 0.89/48 kHz mono/<=3 s unchanged.
- Acoustic bank: `pub const PATCHES: [PatchSpec; 16]` in `src/sampler_banks/acoustic.rs`, appended to `BANKS` after
  `TakkaSampler` with `key: "acoustic", title: "Acoustic"`. Names exactly, in order:
  `["GRAND PIANO", "PIANO SOFT", "PIANO BRIGHT", "UPRIGHT PIANO", "NYLON GUITAR", "STEEL GUITAR", "CLASSIC GTR",
    "ELECTRIC BASS", "CONCERT HARP", "HARPSICHORD", "HARMONICA", "OCARINA", "UKULELE", "HANG DRUM", "TENOR SAX",
    "DAN TRANH"]`.
  Add 10–14 new recordings from Meta (piano/nylon/steel/electric bass), VCSL (grand piano/upright/concert harp/
  harpsichord/harmonica/ocarina/tenor sax/dan tranh), VSCO-2-CE (piano/harp) and FreePats (Spanish guitar/ukulele/hang
  drum) — share one register set across `GRAND PIANO`/`PIANO SOFT`/`PIANO BRIGHT`; guitars use 2–3 register zones;
  looped non-struck sustained entries where appropriate; one-shots fade; all pitched `true`. Roots measured with
  `--probe` and verified by the periodicity checks; launch tones hand-set per patch (soft/closed pianos, bright/open
  pianos, plucked guitars, etc.). Include at least one keyboard split or explicitly note why the acoustic set is
  all multisamples (splits are in the other banks).

- [ ] **Step 1: Write failing pipeline/bank tests**

Extend `tests/sampler_banks.rs`:
```rust
#[test]
fn every_factory_bank_has_sixteen_distinct_patches_and_the_new_banks_resolve() {
    assert!(banks(&[]).iter().any(|b| b.key == "acoustic" && b.title == "Acoustic"));
    for bank in BANKS {
        assert_eq!(bank.patches.len(), 16, "{}", bank.key);
        for patch in bank.patches {
            assert!(sampler_patches::named(patch.name, 48_000.0).is_some());
            assert!(sampler_patches::launch(patch.name).is_some());
            assert_eq!(sampler_patches::zone_count(patch.name), Some(patch.zones.len()));
            assert!(sampler_patches::preview_sample(patch.name, 48_000.0).is_some());
        }
    }
    let credits = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/kits/CREDITS.md")).unwrap();
    for needle in ["VCSL", "VSCO-2-CE", "Sonic Pi", "Meta Open Sound", "FreePats", "CC0"] {
        assert!(credits.contains(needle), "CREDITS.md missing {needle}");
    }
    for entry in &sampler_patches::POOL {
        assert!(credits.contains(entry.name), "CREDITS.md missing pool entry {}", entry.name);
    }
}
```
In `tests/sampler_patches.rs` update all loops to `sampler_banks::BANKS`/`all_patches()`, remove the eight-instrument
count, set the byte budget to `32 * 1024 * 1024`, and skip periodicity when the named `PoolEntry` has `pitched == false`.
In `tests/pitch.rs` update to iterate all banks and skip unpitched entries for `root_of` while still checking every pool
entry is named by a zone.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd rust && cargo nextest run -p acid-app --test sampler_banks --test sampler_patches --test pitch`
Expected: FAIL — Acoustic bank and new POOL entries/source support missing.

- [ ] **Step 3: Extend refresh.py, fetch and shape the Acoustic samples, write the bank**

Implement the source adapters, licence map, `COLLECTIONS`, pitched flag, `--probe`, and credits generation in
`kits/refresh.py`. Add the Acoustic POOL rows and run:
```bash
python3 rust/crates/acid-app/kits/refresh.py --pool-only
```
(use `--probe` while choosing roots; every pitched row must pass correlation >= 0.30). Add `src/sampler_banks/acoustic.rs`
with the sixteen specs, link it in `lib.rs`/`sampler_banks.rs`, update `POOL` in Rust with matching names/pitched flags
and include_bytes paths, and update `credits`/tests. Ensure the pool stays under 32 MiB; trim seconds per row if near the
limit.

- [ ] **Step 4: Add the live bank-switching test**

In `tests/sampler_live.rs` add a test that opens a sampler card, clicks the bank selector (`bank_rect`), picks the
`Acoustic` bank option, filters for `"PIANO"`, clicks `GRAND PIANO`, and asserts
`panel.device_request == Some(Request::SetPatch("GRAND PIANO".to_string()))` and `!panel.patch_card.open`; also assert
the bank menu lists `TakkaSampler` and `Acoustic`.

- [ ] **Step 5: Run tests and gates**

Run: `cd rust && cargo nextest run --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo fmt --check`. Run `python3 rust/crates/acid-app/kits/refresh.py --pool-only` once more to confirm reproducible
bytes/credits (existing 29 WAVs must stay byte-identical; check `git diff --stat`).
Expected: PASS and pool bytes under 32 MiB.

- [ ] **Step 6: Update Progress and commit**

```bash
git add rust/crates/acid-app/kits/refresh.py rust/crates/acid-app/kits/CREDITS.md rust/crates/acid-app/kits/samples rust/crates/acid-app/src/sampler_banks.rs rust/crates/acid-app/src/sampler_banks/acoustic.rs rust/crates/acid-app/src/sampler_patches.rs rust/crates/acid-app/src/lib.rs rust/crates/acid-app/tests/sampler_banks.rs rust/crates/acid-app/tests/sampler_patches.rs rust/crates/acid-app/tests/pitch.rs rust/crates/acid-app/tests/sampler_live.rs "plans/phase 71/01-sampler-banks.md"
git commit -m "feat(sampler): add CC0 refresh pipeline and Acoustic bank"
```

---

### Task 5: Electronic bank

**Files:**
- Create: `rust/crates/acid-app/src/sampler_banks/electronic.rs`
- Modify: `rust/crates/acid-app/src/sampler_banks.rs`, `src/sampler_patches.rs` (POOL), `kits/refresh.py`,
  `kits/CREDITS.md`, `kits/samples/` via refresh.py
- Test: existing `tests/sampler_patches.rs`, `tests/pitch.rs`, `tests/sampler_banks.rs` cover every bank; add any
  electronic-specific assertions in `src/sampler_banks/electronic.rs` unit tests if useful.

**Interfaces:**
- Add `BANKS` entry `key: "electronic", title: "Electronic"`, 16 patches in order:
  `["FM PIANO", "FM KEYS", "TX CLAVISYNTH", "SYNTH BASS", "ACID BASS", "SYNTH LEAD", "SQUARE LEAD", "SAW LEAD",
    "BASS AND LEAD", "SYNTH BRASS", "SYNTH STRINGS", "SYNTH CHOIR", "SYNTH PAD", "SYNTH BELL", "FIFTHS",
    "ELECTRO KIT"]`.
- Add 10–14 new recordings from FreePats CC0 repos (`synth-bass-1/2`, `synth-bass-lead`, `fm-piano1/2`,
  `synth-pad-choir`, `synth-square`, `synth-brass-1/2`, `synth-strings-1/2`, `synth-calliope`, `synth-crystal`,
  `synth-fifths`, `synthesizer-percussion`) and VCSL TX81Z (`Electrophones/TX81Z/...`) plus existing Sonic Pi/VCSL
  bass records. `BASS AND LEAD` is a two-zone split with a bass sample below about MIDI 60 and a lead sample above
  it; `SYNTH STRINGS`, `SYNTH CHOIR` and `SYNTH PAD` loop sustained recordings; `FM PIANO`/`FM KEYS` share a 3-zone
  FM piano register set; `ELECTRO KIT` maps four zones (kick/snare/hat/clap or equivalent) across the keyboard with
  unpitched one-shots where noise-based (`pitched: false`) and nominal roots at their zone starts. All other pitches
  measured and periodic. Tone launches suit each family.

- [ ] **Step 1: Add Electronic patch data, POOL rows and refresh credits**
- [ ] **Step 2: Run `python3 rust/crates/acid-app/kits/refresh.py --pool-only`, verify 29 existing WAVs unchanged and pool under 32 MiB**
- [ ] **Step 3: Run `cd rust && cargo nextest run --workspace`, clippy and fmt; update Progress and commit**

Commit message: `feat(sampler): add Electronic bank` (include all touched files and plan). Expected: PASS.

---

### Task 6: Vocal bank

**Files:** Create `rust/crates/acid-app/src/sampler_banks/vocal.rs`; modify `sampler_banks.rs`, `sampler_patches.rs`
(POOL), `kits/refresh.py`, `kits/CREDITS.md`, `kits/samples/` via refresh; tests as above.

**Interfaces:**
- Add `BANKS` entry `key: "vocal", title: "Vocal"`, 16 patches in order:
  `["CHOIR AAH", "CHOIR OOH", "VOCAL PAD", "VOCAL STAB", "DIVA STAB", "HOUSE VOX", "TRANCE VOX", "AD LIB", "WHISPER",
    "VOCAL PERC", "VOX BREATH", "GROWL", "VOCAL GRUNT", "SPOKEN WORD", "ROBOT VOICE", "CHOIR SPLIT"]`.
- Add 10–14 new recordings from Producer Space CC0 packs (Soulful House Vocals, Euphoric Trance Vocals, Dance Vocal
  Shouts, Vocal Percussion FX, Provocative Whispers, Spoken Quotes, Computer World), Karoryfer 272 Merry Orks
  (vowels/diphthongs/growls/breaths/phrases; exclude Marie Ork) and Sonic Pi `ambi_choir`. `CHOIR AAH`/`CHOIR OOH`/
  `VOCAL PAD` are looped choir/vowel sustains (pitched, measured roots); stabs/one-shots are one-shot zones; `WHISPER`,
  `VOX BREATH` use unpitched or nominal roots only if periodicity fails (prefer pitched where the recording has a clear
  note); `CHOIR SPLIT` is a two-zone split (choir low, stab/voice high); `VOCAL PERC`/`SPOKEN WORD`/`ROBOT VOICE` use
  unpitched one-shot zones with nominal roots inside ranges. `ROBOT VOICE` uses a CC0 computer-voice recording, not
  the same sample as Crazy's `ACCESS DENIED`/`ROBOT SPEAK` (different files).

- [ ] **Step 1: Add Vocal patch data, POOL rows and refresh credits**
- [ ] **Step 2: Run `python3 rust/crates/acid-app/kits/refresh.py --pool-only`; verify existing 29 WAVs unchanged and pool under 32 MiB**
- [ ] **Step 3: Run workspace tests, clippy and fmt; update Progress and commit** `feat(sampler): add Vocal bank`

---

### Task 7: Orchestral bank

**Files:** Create `rust/crates/acid-app/src/sampler_banks/orchestral.rs`; modify `sampler_banks.rs`,
`sampler_patches.rs` (POOL), `kits/refresh.py`, `kits/CREDITS.md`, `kits/samples/` via refresh; tests as above.

**Interfaces:**
- Add `BANKS` entry `key: "orchestral", title: "Orchestral"`, 16 patches in order:
  `["STRINGS FULL", "STRINGS PIZZ", "SOLO VIOLIN", "CELLO", "CELLO PIZZ", "CONTRABASS", "TRUMPET", "FRENCH HORN",
    "TROMBONE", "TUBA", "FLUTE", "OBOE", "CLARINET", "BASSOON", "TIMPANI", "ORCH HARP"]`.
- Add 10–14 new recordings from VSCO-2-CE (strings sections sustain/pizz, solo violin, contrabass, trumpet, horn,
  trombone, tuba, flute, oboe, clarinet, bassoon, harp) and VCSL/VSCO timpani. Sustained strings/brass/winds are looped
  with measured roots; pizzicato/harp/timpani are one-shots; `STRINGS FULL`/`STRINGS PIZZ` use 3 register zones;
  brass/winds use 2–3 zones; `ORCH HARP` 3 zones; `TIMPANI` 3 zones. Tone launch softer/closed for sustain, plucky for
  pizz/harp, open for timpani.

- [ ] **Step 1: Add Orchestral patch data, POOL rows and refresh credits**
- [ ] **Step 2: Run `python3 rust/crates/acid-app/kits/refresh.py --pool-only`; verify existing 29 WAVs unchanged and pool under 32 MiB**
- [ ] **Step 3: Run workspace tests, clippy and fmt; update Progress and commit** `feat(sampler): add Orchestral bank`

---

### Task 8: Percussion bank

**Files:** Create `rust/crates/acid-app/src/sampler_banks/percussion.rs`; modify `sampler_banks.rs`,
`sampler_patches.rs` (POOL), `kits/refresh.py`, `kits/CREDITS.md`, `kits/samples/` via refresh; tests as above.

**Interfaces:**
- Add `BANKS` entry `key: "percussion", title: "Percussion"`, 16 patches in order:
  `["MARIMBA", "VIBRAPHONE", "XYLOPHONE", "GLOCKENSPIEL", "KALIMBA", "TABLA", "DARBUKA", "BONGOS", "CONGAS",
    "WOODBLOCK", "CLAVES", "ANVIL", "BRAKE DRUM", "GONG", "SHAKER", "ACOUSTIC KIT"]`.
- Add 10–14 new recordings from VCSL (marimba, vibraphone, xylophone, glockenspiel, kalimba, darbuka, woodblock, claves,
  anvil, brake drum, gong, shaker/tabla), VSCO-2-CE (glock, percussion) and FreePats `world-percussion` (bongos,
  congas, shakers, claves, tambourine, cajón); use Sonic Pi percussion where CC0 and clean. Pitched mallets use 2–3
  zones with measured roots; hand drums/tabla/bongos/congas use 2 zones each (low/high samples) with roots where
  periodic, or `pitched: false` nominal roots if the hit's resonance is not periodic enough; woodblock/claves/anvil/
  brake drum/shaker are unpitched one-shot zones with nominal roots; gong loops/sustains where suitable; `ACOUSTIC KIT`
  maps four unpitched zones (kick/snare/hats/clap or equivalent) across the keyboard with roots at their zone starts.
  Ensure no recording name/source duplicates another bank's patch (pool reuse is fine).

- [ ] **Step 1: Add Percussion patch data, POOL rows and refresh credits**
- [ ] **Step 2: Run `python3 rust/crates/acid-app/kits/refresh.py --pool-only`; verify existing 29 WAVs unchanged and pool under 32 MiB**
- [ ] **Step 3: Run workspace tests, clippy and fmt; update Progress and commit** `feat(sampler): add Percussion bank`

---

### Task 9: Crazy bank and final bank catalogue assertions

**Files:** Create `rust/crates/acid-app/src/sampler_banks/crazy.rs`; modify `sampler_banks.rs`,
`sampler_patches.rs` (POOL), `kits/refresh.py`, `kits/CREDITS.md`, `kits/samples/` via refresh; tests as above.

**Interfaces:**
- Add `BANKS` entry `key: "crazy", title: "Crazy"` as the seventh and last factory bank, 16 patches in order:
  `["GLITCH ROBOT", "TRAIN WHISTLE", "BRICK SCRAPE", "ACCESS DENIED", "SIREN", "FLEXATONE", "BUBBLES", "ZAP", "ALIEN",
    "VINYL", "BOWED GLASS", "DIDGERIDOO", "OCEAN DRUM", "BOWED CYMBAL", "SCIFI SWEEP", "ROBOT SPEAK"]`.
- Add 10–14 new recordings from Sonic Pi (`glitch_*`, `vinyl_*`, `misc_*`), VCSL (toy train whistle, flexatone, siren,
  didgeridoo, ocean drum, bowed/sustained glass), VSCO-2-CE `Miscellania Raw` (brick scrape, bubbles, zap, alien, bowed
  cymbal), Producer Space Computer World (`ACCESS DENIED`, `ROBOT SPEAK` distinct files) and FreePats
  `synth-scifi`/`sweep-pad` for `SCIFI SWEEP`. Sustained glass/didgeridoo/ocean drum/bowed cymbal/sci-fi sweeps loop
  where periodic, with measured roots; glitch/whistle/scrape/computer phrases are unpitched nominal-root zones;
  `DIDGERIDOO`/`BOWED GLASS`/`OCEAN DRUM`/`BOWED CYMBAL` use 2 zones where register allows; crazy patches are allowed
  wide single zones for textures. `ROBOT SPEAK` and `ACCESS DENIED` use different Producer Space files.
- Final assertions in `tests/sampler_banks.rs`: `BANKS` keys equal
  `["sampler","acoustic","electronic","vocal","orchestral","percussion","crazy"]` and titles equal
  `["TakkaSampler","Acoustic","Electronic","Vocal","Orchestral","Percussion","Crazy"]`; `banks(&[]).len() == 7`;
  every factory bank has 16 voices; total factory patch count 112; every name unique; every bank resolves through
  `named`/`launch`/`zone_count`/`preview_sample`.

- [ ] **Step 1: Add Crazy patch data, POOL rows and refresh credits**
- [ ] **Step 2: Run `python3 rust/crates/acid-app/kits/refresh.py --pool-only`; verify existing 29 WAVs unchanged and pool under 32 MiB**
- [ ] **Step 3: Add final bank catalogue assertions, run workspace tests, clippy and fmt; update Progress and commit** `feat(sampler): add Crazy bank and complete sampler bank catalogue`

---

### Task 10: Guide, pins, credits test and sampler-card screenshot

**Files:**
- Modify: `docs/guide/src/26-the-sampler.md`, `docs/guide/src/27-the-poly-sampler.md`
- Modify: `docs/guide/check.sh`
- Modify: `docs/guide/src/img/README.md`, retake `docs/guide/src/img/sampler-card.png`
- Modify: `rust/crates/acid-app/tests/sampler_banks.rs` if a guide/credits pin test is needed

**Interfaces / copy:**
- `26-the-sampler.md` patch box section: the patch card opens on the current patch's bank; bank selector lists
  `TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`, `Orchestral`, `Percussion`, `Crazy` and `Your Patches` when you
  have patches; `search` filters the selected bank's voices and bank titles; the sixteen existing patches are
  `TakkaSampler`'s; each new bank has sixteen patches built over CC0 recordings with generated credits in
  `kits/CREDITS.md`; multisample and split-zone examples (`GRAND PIANO`, `BASS AND LEAD`, `CHOIR SPLIT`); audition
  headphone stays opt-in and still only previews the hovered row; `NEW PATCH FROM A SAMPLE` is the title-row import
  key; pencil remains on `Your Patches` rows. Update the existing "The sixteen" section heading/table to describe
  `TakkaSampler` plus bank summaries without dropping pinned existing names.
- `27-the-poly-sampler.md`: replace the old "this `PATCH` card keeps its own layout and row count, without the shared
  synth and break patch card's `search` filter row" wording with the shared bank card behaviour, keeping its other
  pinned facts.
- `docs/guide/check.sh`: remove/replace the gone pins claiming sampler cards have no filter/own layout; add facts
  pinning the bank titles/counts, `CC0`, `kits/CREDITS.md`, `GRAND PIANO`, `BASS AND LEAD`, `CHOIR SPLIT`, the shared
  `search` filter, `Your Patches`, `NEW PATCH FROM A SAMPLE`, audition and pencil. Update any count that changes
  ("sixteen patches ship" -> `TakkaSampler` sixteen + six banks; be precise and keep all other page facts).
- Retake `sampler-card.png` on a fresh `Xvfb` display per `img/README.md` (2000x1400, window 1960x1340, fresh
  `TAKKA_ACID_DATA_DIR`, `+` -> `SAMPLER` picker row, patch heading, bank menu or bank card showing banks; pointer
  parked); update its row in `img/README.md` with state and command; remember to kill app and Xvfb by exact PID.

- [ ] **Step 1: Update guide pages and check.sh pins**
- [ ] **Step 2: Retake the screenshot and update `img/README.md`**
- [ ] **Step 3: Run `./docs/guide/check.sh` and Rust gates**

Run: `./docs/guide/check.sh` from repo root, then `cd rust && cargo nextest run --workspace`,
`cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
Also confirm no app/Xvfb left: `pkill -x takka-acid 2>/dev/null || true; pgrep -x takka-acid || true`.
Expected: all PASS; screenshot shows the bank card and matches the updated `img/README.md` row.

- [ ] **Step 4: Update Progress and commit**

```bash
git add docs/guide/src/26-the-sampler.md docs/guide/src/27-the-poly-sampler.md docs/guide/check.sh docs/guide/src/img/README.md docs/guide/src/img/sampler-card.png "plans/phase 71/01-sampler-banks.md"
git commit -m "docs: document sampler banks and retake the sampler card screenshot"
```

---

### Task 11: Ear check, full gates, branch review and PR

**Files:** No product files expected unless review finds something; modify `plans/phase 71/01-sampler-banks.md`
(`## Progress`).

- [ ] **Step 1: Ear-check representative patches** from `EAR_TESTING.md`'s sampler items: `GRAND PIANO` across its
  low/mid/high zones (octave/register), `BASS AND LEAD` split around middle C, a looped choir (`CHOIR AAH`) held past
  its file, and an unpitched percussion/crazy one-shot at its nominal key. Record the verdict here.
- [ ] **Step 2: Run all gates** sequentially: `cd rust && cargo nextest run --workspace`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`; `./docs/guide/check.sh` from root.
  Confirm `pgrep -x takka-acid` empty and no Xvfb started by this round remains.
- [ ] **Step 3: Dispatch the read-only branch reviewer** (fresh subagent, strong tier) with the plan's Files/
  Interfaces blocks and the branch diff against `main`, using the questions in AGENTS.md "Review at the pull request".
  Apply every code/plan finding in the branch, update `## Progress`, rerun gates, and record any finding deliberately
  declined with its reason. Do not open the PR while the review is unreachable or unanswered.
- [ ] **Step 4: Open the pull request** from `sampler-banks` against `main` after the review is addressed; include a
  short summary of the banks, CC0 credits and gates in the PR body.

---

## Progress

- Design doc: committed on `sampler-banks`; builder check found stale-bank-key risk, user/factory name collision, and
  import-key geometry trade-off. Resolved in the design: sampler first bank key is `"sampler"`, factory-first shadowing
  is the documented ruling with no migration, and the sampler uses a 176 px import key via the shared card extras while
  other synths keep 108 px.
- Task 1: `PatchAnswer::Edit`, `PatchCardExtras`, `patch_card_extras`, width-aware `import_rect_for`, `preview_rect`,
  and moved `pencil_rect`/`paint_pencil` into `ui::patch_card` with the `sampler_panel` re-export kept; `patch_card`
  still forwards default extras so other adapters and ids are unchanged. Added inline geometry and headless click tests
  in `ui::patch_card`; the plan's 6 px gap assertion had its sign inverted (`preview.right() - wide.left() + -6.0`),
  so the test asserts the positive gap (`+ 6.0`). Added explicit `Edit` match arms to the six non-sampler adapters
  (unreachable, since they pass no editable predicate) so the new enum variant compiles. Gates: `cargo nextest run
  --workspace` (3351 passed), `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check` all
  passed. Commit: `feat(ui): shared patch card extras for sampler pencil and audition`.
- Task 2: added `sampler_banks` (`SamplerBankSpec`, `TAKKA_BANK = "sampler"`, `USER_BANK`, `USER_TITLE`, `BANKS` as
  `pub static &[SamplerBankSpec]`, `banks`, `bank_of`, `all_patches`) with the current sixteen as `TakkaSampler`;
  renamed `sampler_patches::PATCHES` to `TAKKA_PATCHES` and made all lookups search `all_patches()`; temporary sampler
  card list now builds from `all_patches()` (full shared-card move stays Task 3). `tests/sampler_banks.rs` added with the
  two failing-first tests; `tests/sampler_patches.rs` and `tests/pitch.rs` iterate all banks, the pool budget is 32 MiB,
  the eight-instrument count is removed, and the pinned 29 pitch-class guard stays while unpinned entries get a direct
  50-cent check. `tests/patch_paging_live.rs` only renamed its `PATCHES` references to `TAKKA_PATCHES` so the tree
  compiles. Collision ruling recorded: factory-first precedence, no migration — a pre-existing user patch whose name
  matches a later factory patch is shadowed and a saved song naming it resolves to the factory patch. Evidence: focused
  tests passed, `cargo nextest run --workspace` (3353 passed, 1 skipped), clippy and fmt clean. Commit:
  `feat(sampler): add bank catalogue with current sixteen as TakkaSampler`.
- Task 3: moved the sampler and PolySampler patch card onto the shared `panel.patch_card` bank card. `PanelState` drops
  `sampler_card` and `sampler_card_scroll`, keeping `sampler_preview`, `sampler_hover`, `sampler_audition`,
  `sampler_audition_cache`, cached `sampler_patches` and `sampler_refresh`; `a_card_is_up` and dispatch Escape now route
  through `patch_card.open`, with `close_sampler_card` clearing preview/hover/audition/cache and the global preview.
  `sampler_panel::patch_card` is now a Sampler/PolySampler-only adapter over `patch_card_extras` (title `PATCH`,
  `PatchTips { SamplerBank, SamplerPatch, SamplerPatch }`, `NEW PATCH FROM A SAMPLE`, editable rows only for `user`,
  audition/hover extras, import width 176 px, audition id `sampler-patch-audition` unchanged), installing
  `sampler_banks::banks(&state.sampler_patches)` whenever the card list is not the sampler's and keeping a just-chosen
  `USER_BANK` until `main` refreshes. The heading opens `patch_card.open_on` on the current patch's bank or `USER_BANK`
  and requests both `patch_card.refresh` and `sampler_refresh`; `main`'s `patch_card.refresh` now has a
  Sampler/PolySampler arm reading `list_all_patches` and installing `sampler_banks::banks`, while the `sampler_refresh`
  handler refreshes the cache and requests a card refresh. `service_preview` keys off
  `patch_card.open && sampler_preview` for sampler kinds. Added `tips::Control::SamplerBank` and updated the
  `SamplerPatch` wording. Inline `patch_card` geometry tests now use `patch_card_rows` only and cover the 176 px import
  key and preview key at 0.65x/1.0x/1.6x; live tests cover the shared card, `Your Patches` bank with pencil, import key,
  audition key, PolySampler card, filter/paging, card state assertions, import-label fit at every scale, and audition
  cleanup on CLOSE, outside click, Escape, row pick and the import door. Evidence: focused tests passed,
  `cargo nextest run --workspace` (3356 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean,
  `cargo fmt --check` clean. Commit: `feat(sampler): use shared bank patch card with audition and pencil`.
- Task 4: extended `kits/refresh.py` with `SOURCE_URLS`/`LICENCES` for vcsl, vsco, sp, meta, freepats, producerspace and
  karoryfer, `COLLECTIONS` carrying each collection's display name, page URL and quoted CC0 wording, an 8th `pitched` POOL
  field, `--probe SOURCE PATH` (loudest 8192-sample window past 0.15 s, MIDI 24..=96 scan, top three candidates), the
  pitched-only periodicity gate, and generated `kits/CREDITS.md` with per-used-collection headings/quotes/URLs and
  per-recording rows (name, description, root note/Hz, looped/pitched, URL, licence). Added 14 new acoustic recordings
  (`piano-low/high`, `upright-mid`, `nylon-low/high`, `steel-low/high`, `harp-mid`, `harpsichord-mid`, `harmonica-mid`,
  `ocarina-mid`, `sax-mid`, `ukulele-mid`, `hang-mid`) from Meta Open Sound, VSCO-2-CE, VCSL and FreePats; `DAN TRANH`
  reuses `koto-low/high` and `ELECTRIC BASS` reuses `bass-round/bass-deep`. Roots came from `--probe` and the FFT/periodicity
  measurements; the unpinned 50-cent pitch check settled the four recordings whose autocorrelation top candidate was an
  octave/partial low (harp D4, harpsichord C3, harmonica Special20 C4, nylon picked C5). Pool is 43 recordings, 9.44 MiB; the
  existing 29 WAVs stay byte-identical and two `--pool-only` runs produce identical WAV hashes and CREDITS.md. Added
  `src/sampler_banks/acoustic.rs` with the sixteen exact names in order (grand/soft/bright share the two-register piano set;
  nylon and classic share the two-register nylon set; steel is two zones; all patches multisample, no split because splits
  live in the later banks), appended `acoustic`/`Acoustic` to `BANKS`, added `PoolEntry.pitched` (all current entries
  `true`), skipped periodicity for unpitched entries in `tests/sampler_patches.rs`/`tests/pitch.rs`, added the plan's
  factory-bank/credits test and the live bank-switch/filter/pick test. Evidence: focused tests passed, full
  `cargo nextest run --workspace` (3358 passed, 1 skipped), clippy and fmt clean. Commit:
  `feat(sampler): add CC0 refresh pipeline and Acoustic bank`.
- Task 5: added the Electronic bank. Fourteen new CC0 recordings in the pool: `clavisynth-mid` (VCSL TX81Z), `synth-bass-mid`
  and `acid-bass-mid` (FreePats `synth-bass-1`/`synth-bass-2`), `synth-lead-mid` (`synth-bass-lead`), `square-lead-mid`
  (`synth-square`), `synth-brass-mid` (`synth-brass-1`), looped `synth-strings-mid` (`synth-strings-1`) and looped
  `choir-mid` (`synth-pad-choir`), `bell-mid` (`synth-crystal`), `fifths-mid` (`synth-fifths`), and four unpitched
  FreePats `synthesizer-percussion` one-shots (`kit-kick`, `kit-snare`, `kit-hat`, `kit-clap`). FM PIANO and FM KEYS
  share the existing three-zone VCSL TX81Z FM piano set; BASS AND LEAD splits 0..=59 over the existing Sonic Pi
  `bass-round` and 60..=127 over `synth-lead-mid`; SYNTH STRINGS, SYNTH CHOIR and SYNTH PAD use looped zones; ELECTRO
  KIT maps the four one-shots as 0..=35, 36..=59, 60..=83 and 84..=127 with nominal roots at each zone start. `--probe` and
  the pitch guard settled the root candidates: `clavisynth-mid` measures C6, `bell-mid` C4 and `fifths-mid` C2 (the
  autocorrelation top at F2/C2 was an octave/partial reading). Pool is 57 recordings, 9.22 MiB; the existing 29 WAVs stay
  byte-identical and two `--pool-only` runs produce identical WAV hashes and CREDITS.md. Added
  `src/sampler_banks/electronic.rs` with the sixteen exact names in order, appended `electronic`/`Electronic` to `BANKS`,
  added unit tests for order, shared FM piano zones, the bass/lead split, looped sustains, and the unpitched electro kit,
  and asserted the Electronic bank's key/title in `tests/sampler_banks.rs`. Evidence: focused tests passed, full
  `cargo nextest run --workspace` (3363 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean,
  `cargo fmt --check` clean. Commit: `feat(sampler): add Electronic bank`.
- Task 6: added the Vocal bank. Fourteen new CC0 recordings in the pool: `choir-aah` (Sonic Pi `ambi_choir`), `choir-ooh`
  (Producer Space Soulful House Vocals `Ooh 1`), `vox-pad` (Karoryfer 272 Merry Orks `vowels/ea_from_meat_rr1`), and
  Producer Space `vox-stab` (`VPFX - Ah 1`), `vox-diva` (`SHV ... Hey`), `vox-house` (`SHV ... Come On`), `vox-trance`
  (`ETV Phrase - 008 - Remember`), `vox-adlib` (`ETV Adlib - 001`), `vox-whisper` (`PW - Sweet`), `vox-perc`
  (`VPFX - Kick 5`), `vox-spoken` (`SQ - Change the World`), `vox-robot` (`CW - Warning`, distinct from Crazy's future
  `ACCESS DENIED`/`ROBOT SPEAK`), plus Karoryfer `vox-breath` (`misc/inhale_rr1`) and `vox-growl`
  (`vowels/a_from_car_rr1`). `CHOIR AAH`, `CHOIR OOH` and `VOCAL PAD` loop their sustains; `VOCAL GRUNT` reuses the
  growl recording with a tighter launch; `CHOIR SPLIT` is a 0..=75 looped choir / 76..=127 vocal-stab split (roots 622.25
  and 698.46 Hz, both inside their zones); `VOCAL STAB`, `WHISPER`, `VOCAL PERC`, `VOX BREATH`, `SPOKEN WORD` and
  `ROBOT VOICE` are unpitched one-shot zones with nominal roots. Roots came from `--probe` and the pitch guard: the SHV
  `Ahh` and `All Night Long` recordings are melodic phrases and failed the middle-window root check, so they were replaced
  by the stable `ambi_choir` aah pad and the short `Come On` stab, and `vox-diva`/`vox-house`/`vox-adlib` were trimmed to
  their stable note (`vox-adlib` measured 269.42 Hz, 49 cents under C#4). `refresh.py` now omits its unused-collections
  note once all seven allowed sources are drawn on, and CREDITS.md includes Producer Space and Karoryfer 272 Merry Orks
  headings, quotes and URLs. Pool is 71 recordings, 12.78 MiB; the existing 29 WAVs stay byte-identical and two
  `--pool-only` runs produce identical WAV hashes and CREDITS.md. Added `src/sampler_banks/vocal.rs` with the sixteen
  exact names in order, appended `vocal`/`Vocal` to `BANKS`, added unit tests for order, looped sustains, the choir split,
  unpitched nominal roots and the shared growl, and asserted the Vocal key/title plus Producer Space/Karoryfer credits in
  `tests/sampler_banks.rs`. Evidence: focused pitch/sampler tests passed, full `cargo nextest run --workspace` (3368 passed,
  1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean. Commit:
  `feat(sampler): add Vocal bank`.
- Task 7: added the Orchestral bank. The plan's 10–14 new-recording target conflicted with the required zone layout across sixteen distinct instruments (three-register `STRINGS FULL`/`STRINGS PIZZ`, 2–3 zone brass and winds, three-zone `TIMPANI` and `ORCH HARP`); the supervisor approved Option A — add enough recordings for every required zone count and no unrelated substitutes. Twenty-nine new CC0 recordings were added: VSCO-2-CE cello-section sustain `strings-ens-low` (`susvib_C1`, root measured C2) and cello-section pizz `strings-pizz-low` (`pizzT_C1`, C2), violin-section sustained `strings-ens-mid`/`strings-ens-high` (`VlnEns_susVib_D3`/`D5`, roots D4/D6) and pizz `strings-pizz-mid`/`strings-pizz-high` (`VlnEns_Pizz_A2`/`D5`, A3/D5), solo violin `violin-mid` (`ArcoVib_C5_f`, C5), contrabass `contrabass-mid` (`SusVib_C1`, C2), trumpet `trumpet-low`/`trumpet-high` (C4/C6), french horn `horn-low`/`horn-high` (C2/C4), trombone `trombone-low`/`trombone-high` (D3/C4), tuba `tuba-low`/`tuba-high` (F2/D3), orchestral flute `flute-orch-low`/`flute-orch-high` (C5/C6), oboe `oboe-low`/`oboe-high` (D4/D6), clarinet `clarinet-low`/`clarinet-high` (D4/D6), bassoon `bassoon-low`/`bassoon-high` (C3/C4), orchestral harp `harp-low`/`harp-high` (`KSHarp_D2`/`D6`, D2/D6), and timpani `timpani-low` (VCSL Timpani 2 `Hit_v4_rr1`, 30.23 Hz), `timpani-mid` (VCSL Timpani 2 `Hit_v2_rr1`, 60.29 Hz) and `timpani-high` (VSCO Timpani 1 `Hit_v1_rr1`, 91.20 Hz). Sustained strings, brass and winds loop; pizzicato, harp and timpani are one-shots; `ORCH HARP` reuses the pool's existing `harp-mid` for its middle register; `CELLO` and `CELLO PIZZ` reuse `strings-ens-low` and `strings-pizz-low`. Roots were measured from the shaped recordings (`--probe` plus the Rust `root_of` guard; VSCO's octave labels for these sections sit an octave below the sounding pitch, so the measured roots are used), and every pitched row passes both `refresh.py`'s periodicity check and the tests' periodicity/root check. Added `src/sampler_banks/orchestral.rs` with the sixteen exact names in order, appended `orchestral`/`Orchestral` to `BANKS`, added `POOL` entries (now 100) and the Orchestral key/title assertion in `tests/sampler_banks.rs`, plus orchestral unit tests for order, three-register string sets, shared cello zones, looped sustains, two-to-three zone brass/winds, and three-zone one-shot timpani/harp. Pool is 100 recordings, 17.05 MiB (whole kits + pool 19.04 MiB per refresh), the existing 29 WAVs stay byte-identical, and two `--pool-only` runs produce identical hashes for every WAV and `CREDITS.md`. Evidence: focused `sampler_banks`/`sampler_patches`/`pitch` tests passed, full `cargo nextest run --workspace` (3374 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean. Commit: `feat(sampler): add Orchestral bank`.

- Task 8: added the Percussion bank. The supervisor's ruling allowed up to ~24 new recordings where required zone counts
  need them; this bank adds 25, one over the guideline, because sixteen distinct instruments with the required zone layout
  need 25 recordings beyond the existing marimba set — `MARIMBA` reuses the pool's three-zone VCSL hard-mallet set
  (`marimba-hard-low/mid/high`), and the rest are distinct: two-zone pitched mallets (`VIBRAPHONE` VCSL soft A2/C5 roots
  235.36/1046.40 Hz, `XYLOPHONE` VCSL hard G3/C5 roots 389.69/1052.88 Hz, `GLOCKENSPIEL` VCSL soft C5/C6 roots
  1053.21/2077.74 Hz), one-zone `KALIMBA` (VCSL mbira A4, root 431.54 Hz), two-zone hand drums (`TABLA` Sonic Pi
  `tabla_ghe1`/`tabla_na_o` roots 132.44/305.75 Hz; `BONGOS` VCSL low/high v1 hits roots 258.12/300.86 Hz; `CONGAS` VCSL
  tumba/quinto roots 70.21/108.63 Hz; `DARBUKA` FreePats world-percussion `doom_01_01` pitched root 132.83 Hz and
  `tak_02_01` unpitched nominal D3 146.83 Hz), unpitched one-shots with nominal middle-C roots (`WOODBLOCK` VCSL,
  `CLAVES` FreePats world-percussion, `ANVIL` VCSL, `BRAKE DRUM` VCSL, `SHAKER` FreePats `EggShaker`), pitched one-shot
  `GONG` (VSCO-2-CE `gongHit_f.wav`, root 141.57 Hz; struck hit only, no sustain recording to loop, so "where suitable"
  left it a one-shot), and four unpitched `ACOUSTIC KIT` zones from VCSL (kick/snare/hat/clap, nominal roots 8.18/65.41/
  261.63/1046.50 Hz at zone starts 0/36/60/84). All new pitched rows pass `refresh.py`'s periodicity gate and the tests'
  periodicity/root checks; `darbuka-high` and every unpitched hit are `pitched: false` so the periodicity checks skip
  them. Added `src/sampler_banks/percussion.rs` with the sixteen exact names in order, appended `percussion`/`Percussion`
  to `BANKS`, extended Rust `POOL` to 125 entries and CREDITS.md, added percussion bank assertions/unit tests for order,
  shared marimba set, two-zone mallets and hand drums, unpitched one-shots, gong, and the four-zone acoustic kit. Pool is
  125 recordings, 22.01 MiB total (48 drum voices + 125 sampler recordings per refresh); the existing 100 WAVs stay
  byte-identical and two `--pool-only` runs produce identical hashes for every WAV and `CREDITS.md`. Evidence: focused
  `sampler_banks`/`percussion`/`sampler_patches`/`pitch` tests passed, full `cargo nextest run --workspace` (3380 passed,
  1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean. Commit:
  `feat(sampler): add Percussion bank`.
- Task 9: added the Crazy bank as the seventh and last factory bank. The supervisor approved one over the 10–14 recording
  guideline: adding 15 new CC0 recordings was required because `BOWED GLASS` reuses the pool's existing looped
  `glass-wash-low`/`glass-wash-high` pair (roots 735.35/1177.73 Hz, two looped zones 0..=81 and 82..=127), leaving fifteen
  other patches that each name a distinct sound and collection. New pool rows (15): `glitch-robot` (Sonic Pi `glitch_robot1`),
  `train-whistle` (VCSL toy train whistle `Main_TrainLow_Fall-001`), `brick-scrape` (VSCO-2-CE Miscellania Raw
  `brick_scrape`), `access-denied` (Producer Space `CW - Access Denied.wav`), `siren-whoop` (VCSL `Main_SirenWhistle-002`),
  `flexatone-wobble` (VCSL `flexatone1`), `bubbles` (VSCO `bubbles.wav`), `zap` (VSCO `zap1.wav`), `alien` (VSCO
  `alien1.wav`), `vinyl-hiss` (Sonic Pi `vinyl_hiss`), `didgeridoo-sus` (VCSL `Didgeridoo1_Sus2_Main.wav`), `ocean-drum`
  (VCSL `OceanDrum_Sus_1_Mid.wav`), `bowed-cymbal` (VSCO `Percussion/susCymb1-bow-1.wav`), `scifi-sweep` (FreePats
  `sweep-pad/samples/C4.flac`) and `robot-speak` (Producer Space `CW - Please Try Again.wav`, distinct from
  `access-denied`). Sustained textures loop: `didgeridoo-sus` root 69.30 Hz (C#2, measured), `bowed-cymbal` root 554.37 Hz
  (C#5, measured; a 3.0 s loop read 0.29 in the test's middle-window periodicity, so the 2.0 s loop was used and reads
  0.83), `scifi-sweep` root 261.63 Hz (C4, measured), and `ocean-drum` loops as an unpitched surf texture at nominal F2
  87.31 Hz because its noise does not repeat at a note root. `glitch-robot`, `train-whistle` (nominal D#3 155.56 Hz),
  `brick-scrape`, `access-denied`, `siren-whoop`, `flexatone-wobble`, `bubbles`, `zap`, `alien`, `vinyl-hiss` and
  `robot-speak` are unpitched one-shot zones with nominal roots at middle C (except the whistle). Roots were chosen with
  `--probe` and verified against `refresh.py`'s periodicity gate and the tests' `root_of`/middle-window checks. Pool is
  140 recordings (samples folder 23.11 MiB, 25.10 MiB across the 48 drum voices and pool per refresh); the existing 29 WAVs
  stay byte-identical and two `--pool-only` runs produce identical hashes for every WAV and `CREDITS.md`. Added
  `src/sampler_banks/crazy.rs` with the sixteen exact names in order, appended `crazy`/`Crazy` to `BANKS`, extended the Rust
  `POOL` to 140 entries, and added crazy unit tests for card order, unpitched foley one-shots with distinct ACCESS DENIED
  and ROBOT SPEAK recordings, the reused two-zone bowed glass, and looped sustained textures with pitch flags. Replaced the
  accumulating bank tests in `tests/sampler_banks.rs` with the final assertions: seven factory keys/titles in order,
  `banks(&[]).len() == 7`, sixteen voices per bank, 112 unique factory patch names, every bank resolving through
  `named`/`launch`/`zone_count`/`preview_sample`, and CREDITS naming all seven collections, CC0 and every pool entry.
  Evidence: focused `sampler_banks`/`sampler_patches`/`pitch`/crazy tests passed, full `cargo nextest run --workspace`
  (3385 passed, 1 skipped), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean. Commit:
  `feat(sampler): add Crazy bank and complete sampler bank catalogue`.
- Task 10: updated the guide for the shared sampler bank card and the two follow-ups. `26-the-sampler.md` now describes
  the `BANK:` selector with `TakkaSampler`, `Acoustic`, `Electronic`, `Vocal`, `Orchestral`, `Percussion`, `Crazy` and
  `Your Patches` (when you have patches), 112 patches across the seven factory banks, the shared `search` filter row,
  `NEW PATCH FROM A SAMPLE`, the audition headphone and the pencil on every row; the six-bank summary and multisample/split
  examples (`GRAND PIANO`, `BASS AND LEAD`, `CHOIR SPLIT`); 140 recordings from seven CC0 collections with
  `kits/CREDITS.md` and the one-shot 1 ms/120 ms fades plus the 2 ms sample-voice de-click floor; and the factory-pencil
  copy flow (temporary copy suggested as `NAME (2)`, rename field focused on that name before `SAVE`, `CANCEL`/`DELETE PATCH`
  discarding it, factory patches immutable). `27-the-poly-sampler.md`, `04-the-face.md`, `05-the-three-cards.md`,
  `12-songs-and-demos.md`, `20-reference.md` and `28-the-fm-machine.md` no longer claim the sampler card has its own
  layout without a filter, and state that the sampler/PolySampler `PATCH` cards use the shared card; `20-reference.md` also
  documents the pencil on every row and the factory-copy flow. `docs/guide/check.sh` replaced the old own-layout/no-filter
  pins and the stale "Eight instruments across twenty-nine recordings" count with pins for the bank titles/counts, CC0,
  `kits/CREDITS.md`, `GRAND PIANO`, `BASS AND LEAD`, `CHOIR SPLIT`, the shared `search` filter, `Your Patches`,
  `NEW PATCH FROM A SAMPLE`, `AUDITION`, the pencil on every row, the copy/rename-before-SAVE wording and the fade/de-click
  facts, plus gone guards for the retired sampler-own-layout/no-pencil claims. Retook `docs/guide/src/img/sampler-card.png`
  on fresh `Xvfb :701` (`getdisplaygeometry` `2000 1400`, window `1960x1340`, fresh
  `TAKKA_ACID_DATA_DIR=/tmp/takka-guide-71-samplercard` holding `patches/SAMPLER/GUIDE PAD`): `+` at 1898,104, picker
  `SAMPLER` at 980,520, five seconds, patch heading at 336,1054, bank selector at 725,196, pointer parked at 1990,1390,
  `import -window` uncropped; it shows the shared `PATCH` card with the bank menu open listing all seven factory banks plus
  `Your Patches`, the `search` field, `BANK: TakkaSampler`, the audition headphone, `NEW PATCH FROM A SAMPLE` and the pager. The
  `img/README.md` row and session note record the state, drive and click rects; the debug app and `Xvfb :701` were killed by
  exact PID and `pgrep` printed no `takka-acid` or `Xvfb`. Evidence: `./docs/guide/check.sh` passed; `cargo nextest run
  --workspace` 3395 passed / 1 skipped; `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check`
  clean. Commit: `docs: document sampler banks and retake the sampler card screenshot`.

- Task 11 Step 3 (branch-review findings applied). Review findings and resolutions:
  - **P1 default suggested copy name:** `fold_rename` folded `GRAND PIANO (2)` to `GRAND PIANO 2` when the player
    simply confirmed the prefilled rename field. After the factory-name refusal it now returns `old` unchanged when
    `typed.trim() == old`; factory-name refusal still comes first and still refuses `GRAND PIANO`. Tests added:
    `tests/patch_library.rs::confirming_the_suggested_copy_name_keeps_the_parenthesised_suffix` (`draft_rename` leaves
    `document.name` as `GRAND PIANO (2)` and `save_draft` lands that folder; a second copy suggests `(3)` and factory
    rename still errors) and `main.rs::confirming_the_prefilled_rename_before_save_keeps_the_suggested_copy_name`
    (the main flow committing the focused field's suggested name before `SAVE` banks `GRAND PIANO (2)`). The existing
    live `a_factory_copy_opens_with_the_rename_field_focused_and_save_lit` already presses Enter on the prefilled
    field and asserts the `RenamePatch { old: "GRAND PIANO (2)", typed: "GRAND PIANO (2)" }` request.
  - **P1 FIFTHS root and weakened pitch check:** `fifths-mid.wav` was probed (`--probe freepats
    synth-fifths/samples/C4.flac`: C2 0.98 above C1 0.94) and its loudest past-attack window was spectrum-checked
    (strongest semitone C4 261.63 Hz), and `root_of` measures it at ~261.07 Hz. The autocorrelation peak was a
    sub-octave on a fifth-rich waveform (the 65.41 Hz lag is four periods of C4, correlation 0.94); the recording is a
    C4 lead, so the incorrect C2 65.41 Hz row and zone root were changed to 261.63 Hz in both `kits/refresh.py` and
    `src/sampler_banks/electronic.rs::FIFTHS`. `python3 rust/crates/acid-app/kits/refresh.py --pool-only` was run
    twice: `fifths-mid.wav` stayed byte-identical, `CREDITS.md` now shows C4 (261.63 Hz) and the periodicity gate
    reads 0.87, with identical output both runs. `tests/pitch.rs` restored the exact `|cents| < 50.0` assertion for
    unpinned pitched entries (pinned 29 branch and unpitched skip intact); the full pitch test now passes with no other
    unpinned recording failing, so no other root changed.
  - **P2 cleanups:** `ui/tips.rs` `SamplerPatch`/`SamplerBank` wording now states the pencil is on every row, a
    factory pencil copies into `Your Patches` first, and `Your Patches` holds made/imported/copied patches.
    `PatchCardExtras` gained `edit_tip: Option<tips::Control>` used for the pencil hover (no hard-coded `SamplerEdit`)
    and the sampler adapter passes `Some(tips::Control::SamplerEdit)`. `patch_library::free_copy_name` now delegates
    to `persist::free_name(factory, |name| sampler_patches::ships(name) || dir.join(name).exists())`, removing the
    duplicate suffix loop; existing `(2)`/`(3)` tests stay green. `ui/sampler_panel.rs` dropped the stale
    `CardRows::preview` geometry and the unused `filter = false` branch (`card_rows_with_filter` became `card_rows`,
    always reserving the filter row), and `CardAnswer::Edit`'s doc comment no longer says "owned row".
    `refresh.py`'s POOL comment lists `pitched` as the eighth field. `patch_library::open_factory_draft` dropped the
    dead `compile` (its `rate` argument is now `_rate`; `main` compiles via `draft_patch`).
    `ui/mod.rs::open_factory_copy_card` reuses `selected_device_number()`.
  - **P2 tests added:** `tests/sampler_live.rs::a_stale_bank_list_is_rebuilt_on_the_first_sampler_card_frame` (FM/break
    banks left on `panel.patch_card` are rebuilt to sampler banks on the first frame, no FM/break voices leak, the
    default returns to `TakkaSampler`/`SAMPLER INIT`, a requested `Acoustic` bank stays selected and shows
    `GRAND PIANO`, and a requested `Your Patches` bank survives the rebuild);
    `main.rs::cancelling_after_the_first_save_restores_the_saved_copy_and_its_name` (after an initial `SAVE`, a later
    unsaved edit plus `CANCEL` restores the banked copy and its wanted name, not the factory patch);
    `tests/pitch.rs::unpitched_zones_root_a_midi_key_inside_their_range` (every `pitched: false` zone's nominal root
    is within 25 cents of a MIDI note that lies inside the zone's key range).
  - **P2 guide:** `docs/guide/src/26-the-sampler.md` names all sixteen `Acoustic` patches including `ELECTRIC BASS`,
    `NYLON GUITAR`, `STEEL GUITAR` and `CLASSIC GTR`, and says one to four recordings/notes instead of two or three;
    `docs/guide/check.sh` gained pins for `ELECTRIC BASS` and the one-to-four wording. No deliberate deferrals.
  - Evidence: `cargo nextest run --workspace` 3400 passed / 1 skipped; `cargo clippy --workspace --all-targets -- -D
    warnings` clean; `cargo fmt --check` clean; `./docs/guide/check.sh` ok; `refresh.py --pool-only` twice
    reproducible; no app/Xvfb started. Commit: `fix(sampler): address branch review findings`.
- Task 11 closeout: final gates rerun after review fixes — `cargo nextest run --workspace` 3400 passed / 1 skipped,
    `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean, `./docs/guide/check.sh` ok;
  no `takka-acid` or Xvfb left by this round. Branch pushed and PR opened:
  <https://github.com/iansaiccount/takkaacid/pull/120> from `sampler-banks` against `main`. The player's ear check on
  representative new-bank patches (GRAND PIANO registers, BASS AND LEAD split, CHOIR AAH loop, unpitched percussion/crazy
  one-shot) is noted on the PR for human confirmation; all automated evidence is green.
